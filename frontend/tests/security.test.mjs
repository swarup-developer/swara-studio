import assert from 'node:assert/strict';
import { test, after } from 'node:test';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import ts from 'typescript';

const dir = mkdtempSync(join(tmpdir(), 'swara-tests-'));
after(() => rmSync(dir, { recursive: true, force: true }));
for (const name of ['parser', 'midi', 'markup']) {
	const input = readFileSync(new URL(`../src/lib/${name}.ts`, import.meta.url), 'utf8');
	const output = ts.transpileModule(input, {
		compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ES2022 }
	}).outputText.replace(/from '\.\/parser'/g, "from './parser.mjs'");
	writeFileSync(join(dir, name + '.mjs'), output);
}
const { safeInline } = await import(pathToFileURL(join(dir, 'markup.mjs')));
const { parseMidiBuffer, exportEventsToMidi } = await import(pathToFileURL(join(dir, 'midi.mjs')));

test('markdown escapes HTML and blocks disguised protocol-relative links', () => {
	assert.equal(safeInline('<img src=x onerror=alert(1)>', '', 'blog'), '&lt;img src=x onerror=alert(1)&gt;');
	for (const link of ['[bad](javascript:alert)', '[bad](/\t/example.com)', '[bad](/\\example.com)', '[bad](//example.com)', '[bad](/\n/example.com)']) {
		assert.ok(!safeInline(link, '', 'blog').includes('<a'));
	}
	assert.ok(safeInline('[help](getting-started)', '', 'help').includes('/help/article/?slug=getting-started'));
});

const midi = (track) => new Uint8Array([
	77,84,104,100,0,0,0,6,0,0,0,1,1,224,
	77,84,114,107,0,0,0,track.length,...track
]).buffer;
test('malformed MIDI lengths and status values are rejected', () => {
	assert.throws(() => parseMidiBuffer(midi([0x80,0x80,0x80,0x80,0x00])));
	assert.throws(() => parseMidiBuffer(midi([0, 0x01, 0x02])));
	assert.throws(() => parseMidiBuffer(midi([0, 0xff, 0x01, 20, 0])));
});
test('overlapping notes do not retain stale note-off events', async () => {
	const blob = exportEventsToMidi([
		{ midi: [60], startBeat: 0, durationBeats: 2, velocity: 0.8, label: 'C4' },
		{ midi: [60], startBeat: 1, durationBeats: 3, velocity: 0.8, label: 'C4' },
	]);
	const { events } = parseMidiBuffer(await blob.arrayBuffer());
	assert.equal(events.length, 2);
	assert.equal(events[0].durationBeats, 1);
	assert.equal(events[1].durationBeats, 3);
});

test('Google SDK failures do not leave a dead script or prevent retry', async () => {
	const input = readFileSync(new URL('../src/lib/googleSignIn.ts', import.meta.url), 'utf8');
	writeFileSync(join(dir, 'googleSignIn.mjs'), ts.transpileModule(input, {
		compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ES2022 }
	}).outputText);
	const { loadGoogleIdentity, GOOGLE_SCRIPT_URL } = await import(pathToFileURL(join(dir, 'googleSignIn.mjs')));
	let mounted = null;
	class FakeScript extends EventTarget {
		remove() { if (mounted === this) mounted = null; }
	}
	const fakeIdentity = { initialize() {}, renderButton() {} };
	globalThis.window = { setTimeout, clearTimeout };
	globalThis.document = {
		querySelector: () => mounted,
		createElement: () => new FakeScript(),
		head: { appendChild: (script) => { mounted = script; } }
	};
	try {
		const first = loadGoogleIdentity(100);
		assert.equal(mounted.src, GOOGLE_SCRIPT_URL);
		mounted.dispatchEvent(new Event('error'));
		await assert.rejects(first, /could not be loaded/);
		assert.equal(mounted, null);
		const retry = loadGoogleIdentity(100);
		assert.equal(mounted.src, GOOGLE_SCRIPT_URL);
		window.google = { accounts: { id: fakeIdentity } };
		mounted.dispatchEvent(new Event('load'));
		assert.equal(await retry, fakeIdentity);
		assert.equal(await loadGoogleIdentity(), fakeIdentity);
	} finally {
		delete globalThis.window;
		delete globalThis.document;
	}
});
