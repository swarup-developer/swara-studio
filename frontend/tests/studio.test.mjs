import assert from 'node:assert/strict';
import { test, after } from 'node:test';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import ts from 'typescript';

const dir = mkdtempSync(join(tmpdir(), 'swara-studio-'));
after(() => rmSync(dir, { recursive: true, force: true }));
async function load(name) {
	const source = readFileSync(new URL(`../src/lib/${name}.ts`, import.meta.url), 'utf8');
	const js = ts.transpileModule(source, {
		compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ES2022 }
	}).outputText.replace("from './parser'", "from './parser.mjs'")
		.replace("import { base } from '$app/paths';", "const base = '';");
	const path = join(dir, name + '.mjs');
	writeFileSync(path, js);
	return import(pathToFileURL(path));
}
const {parseScore, eventsToNotationText, midiToWestern, analyzePastedNotes} = await load('parser');
const {exportEventsToMidi, parseMidiBuffer, parseMusicXmlText} = await load('midi');
const {performanceNotes, renderEventsToWav} = await load('audio');
const {convertWesternTokensToSargam} = await load('sargam');
const {waitForGoogleButton} = await load('googleSignIn');

async function roundTrip(score, bpm = 120) {
	const {events, totalBeats, unknown} = parseScore(score);
	assert.deepEqual(unknown, []);
	const blob = exportEventsToMidi(events, bpm, 0, totalBeats);
	return parseMidiBuffer(await blob.arrayBuffer());
}
function track(bytes) {
	return new Uint8Array([77,84,104,100,0,0,0,6,0,0,0,1,1,224,
		77,84,114,107,0,0,0,bytes.length+4,...bytes,0,255,47,0]).buffer;
}

test('rests survive text and MIDI including leading and trailing silence', async () => {
	const result = await roundTrip('- C4 -:2 D4 -:4', 110);
	assert.equal(result.totalBeats, 9);
	const parsed = parseScore(eventsToNotationText(result.events, result.totalBeats));
	assert.deepEqual(parsed.events.map(e => e.startBeat), [1,4]);
	assert.equal(parsed.totalBeats, 9);
});

test('short and long events retain their durations', async () => {
	const {events} = await roundTrip('C4:0.03125 D4:0.0625 E4:17');
	const score = parseScore(eventsToNotationText(events));
	assert.deepEqual(score.events.map(e => e.durationBeats), [0.03125,0.0625,17]);
	assert.deepEqual(score.unknown, []);
	assert.equal(parseScore('C4:-1').events.length, 0);
});

test('all 128 pitches round trip through Western, Sargam and MIDI', async () => {
	const pitches = Array.from({length:128}, (_,i) => i);
	const western = pitches.map(midiToWestern).join(' ');
	for (const root of [60, 66, 71]) {
		const score = parseScore(convertWesternTokensToSargam(western, root), 4, root);
		assert.deepEqual(score.events.flatMap(e => e.midi), pitches);
	}
	assert.deepEqual((await roundTrip(western)).events.flatMap(e => e.midi), pitches);
});

test('chord pitches with unequal note lengths and quiet velocities survive notation', async () => {
	const data = await roundTrip('!0.007874015748031496 C4:3 @0 D4 @0.5 E4');
	const reparsed = parseScore(eventsToNotationText(data.events));
	assert.deepEqual(reparsed.events.map(e => [e.startBeat,e.durationBeats]), [[0,3],[0,1],[0.5,1]]);
	assert.equal(reparsed.events[0].velocity, 1/127);
	assert.equal(reparsed.totalBeats, 3);
});

test('overlapping identical note-ons are paired in arrival order', () => {
	const input = track([0,144,60,80, 120,144,60,100, 120,128,60,0, 120,128,60,0]);
	const {events} = parseMidiBuffer(input);
	assert.deepEqual(events.map(e => [e.startBeat, e.durationBeats]), [[0,0.5],[0.25,0.5]]);
});

test('a tempo change inside a held note preserves elapsed time', () => {
	const input = track([0,144,60,64, 131,96,255,81,3,15,66,64, 131,96,128,60,0]);
	const score = parseMidiBuffer(input);
	assert.equal(score.bpm,120);
	assert.equal(score.events[0].durationBeats,3);
	assert.equal(score.totalBeats * 60 / score.bpm,1.5);
});

test('bad track counts, empty chords and duplicate chord notes', async () => {
	const bytes = await exportEventsToMidi(parseScore('C4').events).arrayBuffer();
	new DataView(bytes).setUint16(10,2);
	assert.throws(() => parseMidiBuffer(bytes), /missing declared tracks/);
	assert.ok(parseScore('[]').unknown.length);
	assert.deepEqual(parseScore('[C4 C4]').events[0].midi, [60]);
});

test('MusicXML part, chord and voice cursors are independent', t => {
	// DOM fixture models the nodes returned by the browser's XML parser.
	function el(localName, values = {}, children = []) {
		return {localName, children, querySelector: key => key in values ? {textContent:String(values[key])} : null};
	}
	const note = (step, duration, extra = {}) => el('note', {'pitch > step':step,duration,...extra});
	const part = children => ({querySelectorAll: () => [el('measure',{},children)]});
	const parts = [
		part([note('C',2), note('E',1,{chord:true}), el('backup',{duration:2}),
			el('forward',{duration:1}), note('G',1)]),
		part([note('A',3)])
	];
	globalThis.DOMParser = class {
		parseFromString() {return {querySelector:()=>null,querySelectorAll:()=>parts};}
	};
	t.after(() => delete globalThis.DOMParser);
	const data = parseMusicXmlText('<score-partwise/>');
	assert.equal(data.totalBeats,3);
	assert.deepEqual(data.events.map(e => [e.label,e.startBeat,e.durationBeats]),
		[['C4',0,2],['E4',0,1],['A4',0,3],['G4',1,1]]);
});

test('live and offline note planning supports seek, bass and precise chord attacks', () => {
	const [ev] = parseScore('C4:4').events;
	const notes = performanceNotes(ev,0.5,2,{autoAccomp:true},0.75);
	assert.deepEqual(notes.map(n => n.note),[62,50]);
	assert.equal(notes[0].duration,1.25);
	assert.equal(performanceNotes(ev,0.5,0,{},2).length,0);
	const [chord] = parseScore('[C4 E4 G4]').events;
	assert.ok(performanceNotes(chord,0.5,0,{humanize:false}).every(n => n.offset === 0));
});

test('WAV limit applies to musical duration before reverb tail', async t => {
	globalThis.OfflineAudioContext = class {
		constructor(channels, length, rate) {
			assert.equal(length, 606 * rate);
			throw new Error('reached renderer');
		}
	};
	t.after(() => delete globalThis.OfflineAudioContext);
	await assert.rejects(renderEventsToWav([],120,0,{totalBeats:1200}), /reached renderer/);
	await assert.rejects(renderEventsToWav([],120,0,{totalBeats:1201}), /10 minutes/);
});

test('Google button waits for layout and observes late visibility changes', async t => {
	let notify;
	let width = 0;
	globalThis.window = {setTimeout,clearTimeout,setInterval,clearInterval};
	globalThis.MutationObserver = class {
		constructor(fn) {notify = fn;}
		observe(_target, options) {assert.equal(options.attributes,true);}
		disconnect() {}
	};
	globalThis.getComputedStyle = () => ({opacity:'1',visibility:'visible'});
	t.after(() => {
		delete globalThis.window;
		delete globalThis.MutationObserver;
		delete globalThis.getComputedStyle;
	});
	const frame = {isConnected:true,src:'https://accounts.google.com/gsi/button',
		getBoundingClientRect:()=>({width,height:40})};
	const slot = {querySelector:selector=>selector === 'iframe' ? frame : null};
	const signal = new AbortController().signal;
	await assert.rejects(waitForGoogleButton(slot,signal,10),/did not display/);
	const pending = waitForGoogleButton(slot,signal,100);
	width = 240;
	notify();
	await pending;
});

test('pasted song notes are auto-detected and converted to playable piano notation', () => {
	const numbered = analyzePastedNotes('Bollywood song\nTempo: 100 BPM\n1 2 3 4 | 5 6 7 1\'\n1. 2. 3.');
	assert.equal(numbered.kind, 'numbered');
	assert.equal(numbered.bpm, 100);
	assert.equal(numbered.noteCount, 11);
	assert.deepEqual(parseScore(numbered.text).unknown, []);
	assert.ok(numbered.text.startsWith('Sa Re Ga Ma'));
	assert.ok(numbered.text.includes("Sa'"));

	const sargamUpper = analyzePastedNotes("Sa Re Ga Ma Pa Dha Ni Sa'");
	assert.equal(sargamUpper.kind, 'sargam');
	assert.equal(sargamUpper.noteCount, 8);
	assert.ok(sargamUpper.text.includes("Sa'"));

	const deva = analyzePastedNotes('सा रे गा मा | पा धा नि सां');
	assert.equal(deva.kind, 'sargam');
	assert.deepEqual(parseScore(deva.text).unknown, []);

	const western = analyzePastedNotes('C4 D4 E4 F4 | G4 A4 B4 C5');
	assert.equal(western.kind, 'western');
	assert.equal(parseScore(western.text).events.length, 8);
	assert.equal(western.bpm, undefined);
});

test('very long pauses are serialized as valid MIDI deltas', async () => {
	const data = await roundTrip('C4 -:600000 D4');
	assert.equal(data.events[1].startBeat,600001);
	assert.equal(data.totalBeats,600002);
});

test('failed sign-out leaves session state alone and success notifies other tabs', async t => {
	const auth = await load('auth');
	const calls = [];
	const oldFetch = globalThis.fetch;
	globalThis.window = { dispatchEvent: e => calls.push(e.type) };
	const storage = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
	Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
		getItem: () => null, setItem: key => calls.push(key), removeItem: key => calls.push(key)
	}});
	t.after(() => {
		globalThis.fetch = oldFetch;
		delete globalThis.window;
		if (storage) Object.defineProperty(globalThis, 'localStorage', storage);
		else delete globalThis.localStorage;
	});
	globalThis.fetch = async () => ({ok:false});
	assert.equal(await auth.logoutCurrentUser(),false);
	globalThis.fetch = async () => { throw new Error('Offline'); };
	assert.equal(await auth.logoutCurrentUser(),false);
	assert.deepEqual(calls, []);
	globalThis.fetch = async () => ({ok:true});
	assert.equal(await auth.logoutCurrentUser(),true);
	assert.deepEqual(calls,[auth.AUTH_TOKEN_KEY,auth.AUTH_CHANGE_KEY,'swara-auth-changed']);
});

test('drum patterns retain their percussion channel, chords and final rest', async () => {
	const pattern = parseScore('[C2 F#2]:0.25 -:0.75 D2:0.25 -:2.75');
	const bytes = await exportEventsToMidi(pattern.events,108,0,pattern.totalBeats,true).arrayBuffer();
	const imported = parseMidiBuffer(bytes);
	assert.equal(imported.percussion,true);
	assert.deepEqual(imported.events.map(e => e.midi),[[36,42],[38]]);
	assert.equal(imported.totalBeats,4);
	assert.equal(imported.bpm,108);
	assert.equal((await roundTrip('C2 D2')).percussion,false);
});
