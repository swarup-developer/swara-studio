import { clampMidi, midiToWestern, type NoteEvent } from './parser';

function writeVarLen(value: number): number[] {
	let v = Math.max(0, Math.floor(value));
	let buffer = v & 0x7f;
	const bytes: number[] = [];
	while ((v >>>= 7) > 0) {
		buffer <<= 8;
		buffer |= (v & 0x7f) | 0x80;
	}
	while (true) {
		bytes.push(buffer & 0xff);
		if (buffer & 0x80) buffer >>>= 8;
		else break;
	}
	return bytes;
}

export function exportEventsToMidi(events: NoteEvent[], bpm = 110, transpose = 0, totalBeats = 0, percussion = false): Blob {
	const channel = percussion ? 9 : 0; // General MIDI percussion uses channel 10.
	const ppq = 480;
	const mpq = Math.round(60_000_000 / Math.max(40, Math.min(240, bpm)));

	// Prevent overlapping identical-pitch notes from cutting each other short
	const sorted = [...events].sort((a, b) => a.startBeat - b.startBeat);
	const rawMessages: { tick: number; bytes: number[]; order: number }[] = [];
	const activeEnd = new Map<number, { tick: number; bytes: number[]; order: number }>();

	for (const ev of sorted) {
		const startTick = Math.round(ev.startBeat * ppq);
		const endTick = Math.max(startTick + 1, Math.round((ev.startBeat + ev.durationBeats) * ppq));
		const vel = Math.round(Math.max(1, Math.min(127, ev.velocity * 127)));
		for (const m of new Set(ev.midi)) {
			const note = clampMidi(m + transpose);
			const prevEnd = activeEnd.get(note);
			if (prevEnd !== undefined && prevEnd.tick > startTick) prevEnd.tick = startTick;
			rawMessages.push({ tick: startTick, bytes: [0x90 | channel, note, vel], order: 1 });
			const off = { tick: endTick, bytes: [0x80 | channel, note, 0], order: 0 };
			rawMessages.push(off);
			activeEnd.set(note, off);
		}
	}
	rawMessages.sort((a, b) => a.tick - b.tick || a.order - b.order);

	const track: number[] = [
		0x00, 0xff, 0x51, 0x03,
		(mpq >>> 16) & 0xff,
		(mpq >>> 8) & 0xff,
		mpq & 0xff
	];

	// A MIDI delta is at most four bytes. Split very long rests into
	// legal deltas separated by empty text events.
	function writeDelta(delta: number) {
		if (!Number.isSafeInteger(delta) || delta > 480 * 1e8) throw new Error('Score is too long for MIDI export.');
		while (delta > 0x0fffffff) {
			track.push(...writeVarLen(0x0fffffff), 0xff, 0x01, 0x00);
			delta -= 0x0fffffff;
		}
		track.push(...writeVarLen(delta));
	}
	let prevTick = 0;
	for (const msg of rawMessages) {
		const delta = Math.max(0, msg.tick - prevTick);
		prevTick = msg.tick;
		writeDelta(delta);
		track.push(...msg.bytes);
	}
	writeDelta(Math.max(0, Math.round(totalBeats * ppq) - prevTick));
	track.push(0xff, 0x2f, 0x00);

	const header = [
		0x4d, 0x54, 0x68, 0x64,
		0x00, 0x00, 0x00, 0x06,
		0x00, 0x00,
		0x00, 0x01,
		(ppq >>> 8) & 0xff, ppq & 0xff
	];

	const len = track.length;
	const trackHeader = [
		0x4d, 0x54, 0x72, 0x6b,
		(len >>> 24) & 0xff,
		(len >>> 16) & 0xff,
		(len >>> 8) & 0xff,
		len & 0xff
	];

	return new Blob([new Uint8Array([...header, ...trackHeader, ...track])], {
		type: 'audio/midi'
	});
}

// Lightweight Standard MIDI File (.mid) importer — zero external dependencies.
export function parseMidiBuffer(buffer: ArrayBuffer): { events: NoteEvent[]; bpm: number; totalBeats: number; percussion: boolean } {
	const data = new DataView(buffer);
	let offset = 0;

	const readStr = (len: number) => {
		let s = '';
		for (let i = 0; i < len && offset + i < data.byteLength; i++) {
			s += String.fromCharCode(data.getUint8(offset + i));
		}
		offset += len;
		return s;
	};
	const readVarLen = (end: number) => {
		let value = 0;
		for (let i = 0; i < 4 && offset < end; i++) {
			const b = data.getUint8(offset++);
			value = value * 128 + (b & 0x7f);
			if ((b & 0x80) === 0) return value;
		}
		throw new Error('Invalid MIDI variable-length value.');
	};

	if (data.byteLength < 14 || data.byteLength > 5_000_000 || readStr(4) !== 'MThd') {
		throw new Error('Invalid MIDI file (missing MThd header).');
	}
	const headerLen = data.getUint32(offset);
	offset += 4;
	const _format = data.getUint16(offset);
	const trackCount = data.getUint16(offset + 2);
	const division = data.getUint16(offset + 4);
	if (headerLen < 6 || offset + headerLen > data.byteLength || _format > 1 || trackCount < 1 || division === 0 || (division & 0x8000)) {
		throw new Error('Unsupported or malformed MIDI header.');
	}
	offset += headerLen;

	const ppq = division & 0x8000 ? 480 : Math.max(1, division);
	let lastTick = 0;
	const channels = new Set<number>();
	const tempos: {tick: number; mpq: number; beat: number}[] = [{tick: 0, mpq: 500000, beat: 0}];
	const rawNotes: { midi: number; startTick: number; endTick: number; velocity: number }[] = [];

	for (let t = 0; t < trackCount; t++) {
		if (offset + 8 > data.byteLength) throw new Error("MIDI file is missing declared tracks.");
		const chunkId = readStr(4);
		const trackLen = data.getUint32(offset);
		offset += 4;
		const trackEnd = offset + trackLen;
		if (trackEnd > data.byteLength) throw new Error("Truncated MIDI track.");
		if (chunkId !== 'MTrk') {
			offset = trackEnd;
			t--; // Non-track chunks do not satisfy the declared track count.
			continue;
		}

		let tick = 0;
		let runningStatus = 0;
		const openNotes = new Map<string, { startTick: number; velocity: number }[]>();
		let pendingNotes = 0;

		while (offset < trackEnd) {
			tick += readVarLen(trackEnd);
			if (offset >= trackEnd) throw new Error("Missing MIDI event.");
			let status = data.getUint8(offset);
			if (status < 0x80) {
				status = runningStatus;
				if (!status) throw new Error("Invalid MIDI running status.");
			} else {
				offset += 1;
				if (status < 0xf0) runningStatus = status;
			}

			if (status === 0xff) {
				if (offset >= trackEnd) throw new Error("Truncated MIDI meta event.");
				const metaType = data.getUint8(offset++);
				const len = readVarLen(trackEnd);
				if (offset + len > trackEnd) throw new Error("Truncated MIDI event.");
				if (metaType === 0x51 && len === 3 && offset + 3 <= trackEnd) {
					const mpq =
						(data.getUint8(offset) << 16) |
						(data.getUint8(offset + 1) << 8) |
						data.getUint8(offset + 2);
					if (mpq > 0) tempos.push({tick, mpq, beat: 0});
				}
				offset += len;
				if (metaType === 0x2f) break;
				continue;
			}
			if (status === 0xf0 || status === 0xf7) {
				const len = readVarLen(trackEnd);
				if (offset + len > trackEnd) throw new Error("Truncated MIDI event.");
				offset += len;
				continue;
			}

			if (status >= 0xf0) throw new Error("Unsupported MIDI system message.");
			const msgType = status & 0xf0;
			const channel = status & 0x0f;
			if (msgType === 0xc0 || msgType === 0xd0) {
				if (offset >= trackEnd || data.getUint8(offset) > 127) throw new Error("Invalid MIDI channel message.");
				offset += 1;
				continue;
			}
			if (offset + 2 > trackEnd) throw new Error("Truncated MIDI channel message.");
			const d1 = data.getUint8(offset++);
			const d2 = data.getUint8(offset++);
			if (d1 > 127 || d2 > 127) throw new Error("Invalid MIDI data byte.");

			const key = `${channel}:${d1}`;
			if (msgType === 0x90 && d2 > 0) {
				if (++pendingNotes + rawNotes.length > 20_000) throw new Error('MIDI file has too many notes.');
				const queue = openNotes.get(key) ?? [];
				queue.push({ startTick: tick, velocity: d2 / 127 });
				openNotes.set(key, queue);
			} else if (msgType === 0x80 || (msgType === 0x90 && d2 === 0)) {
				const open = openNotes.get(key)?.shift();
				if (open) {
					channels.add(channel);
					pendingNotes--;
					rawNotes.push({
						midi: Math.max(0, Math.min(127, d1)),
						startTick: open.startTick,
						endTick: Math.max(open.startTick + 1, tick),
						velocity: open.velocity
					});
					if (!openNotes.get(key)?.length) openNotes.delete(key);
				}
			}
		}
		lastTick = Math.max(lastTick, tick);
		offset = trackEnd;
	}

	// Studio uses one BPM. Integrate the tempo map to preserve elapsed time,
	// including notes spanning a change and tempo events in separate tracks.
	tempos.sort((a, b) => a.tick - b.tick);
	let initial = tempos[0];
	for (const tempo of tempos) if (!tempo.tick) initial = tempo;
	const bpm = Math.max(40, Math.min(240, Math.round(60_000_000 / initial.mpq)));
	// Integer microseconds per beat introduce rounding even in our own exports.
	const baseMpq = initial.mpq === Math.round(60_000_000 / bpm) ? initial.mpq : 60_000_000 / bpm;
	const ticksPerUnit = baseMpq * ppq;
	for (let i = 1; i < tempos.length; i++) {
		const prev = tempos[i - 1];
		tempos[i].beat = prev.beat + (tempos[i].tick - prev.tick) * prev.mpq / ticksPerUnit;
	}
	function position(tick: number) {
		let lo = 0, hi = tempos.length;
		while (hi - lo > 1) {
			const mid = (lo + hi) >>> 1;
			if (tempos[mid].tick <= tick) lo = mid;
			else hi = mid;
		}
		const t = tempos[lo];
		return t.beat + (tick - t.tick) * t.mpq / ticksPerUnit;
	}
	rawNotes.sort((a, b) => a.startTick - b.startTick || a.midi - b.midi);
	const events: NoteEvent[] = [];
	const groups = new Map<string, NoteEvent>();
	let totalBeats = position(lastTick);
	for (const n of rawNotes) {
		const startBeat = position(n.startTick);
		const endBeat = position(n.endTick);
		totalBeats = Math.max(totalBeats, endBeat);
		const key = `${n.startTick}:${n.endTick}:${n.velocity}`;
		const chord = groups.get(key);
		if (chord && !chord.midi.includes(n.midi)) {
			chord.midi.push(n.midi);
			chord.label = `[${chord.midi.map(midiToWestern).join(' ')}]`;
		} else {
			const event = { midi: [n.midi], startBeat, durationBeats: endBeat - startBeat,
				label: midiToWestern(n.midi), velocity: n.velocity };
			events.push(event);
			groups.set(key, event);
		}
	}
	return { events, bpm, totalBeats, percussion: channels.size === 1 && channels.has(9) };
}

/**
 * Lightweight MusicXML (.xml / .musicxml) importer — extracts notes, octaves, alters, and durations.
 */
export function parseMusicXmlText(xmlText: string): { events: NoteEvent[]; totalBeats: number } {
	if (xmlText.length > 5_000_000 || /<!ENTITY/i.test(xmlText)) throw new Error('Unsupported MusicXML document.');
	const doc = new DOMParser().parseFromString(xmlText, 'application/xml');
	const parserErr = doc.querySelector('parsererror');
	if (parserErr) {
		throw new Error('Invalid MusicXML file.');
	}
	const stepMap: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
	const events: NoteEvent[] = [];
	let totalBeats = 0;
	const parts = Array.from(doc.querySelectorAll('score-partwise > part'));
	if (!parts.length) throw new Error('Expected a partwise MusicXML score.');
	for (const part of parts) {
		let divisions = 1, beat = 0, previousStart = 0, end = 0;
		for (const measure of part.querySelectorAll('measure')) {
			const start = beat;
			for (const el of measure.children) {
				if (el.localName === 'attributes') {
					const value = el.querySelector('divisions')?.textContent;
					if (value) divisions = Number(value);
					if (!Number.isFinite(divisions) || divisions <= 0) throw new Error('Invalid MusicXML divisions.');
					continue;
				}
				if (!['note', 'backup', 'forward'].includes(el.localName) || el.querySelector('grace')) continue;
				const duration = Number(el.querySelector('duration')?.textContent ?? 1) / divisions;
				if (!Number.isFinite(duration) || duration <= 0 || duration > 1000) throw new Error('Invalid MusicXML duration.');
				if (el.localName === 'backup') {
					beat = Math.max(start, beat - duration);
					continue;
				}
				const chord = el.querySelector('chord');
				if (!chord) {
					previousStart = beat;
					beat += duration;
				}
				end = Math.max(end, previousStart + duration);
				if (el.localName !== 'note' || el.querySelector('rest')) continue;
				const step = el.querySelector('pitch > step')?.textContent?.trim();
				if (!step || !Object.hasOwn(stepMap, step)) continue;
				const octave = Number(el.querySelector('pitch > octave')?.textContent ?? 4);
				const alter = Number(el.querySelector('pitch > alter')?.textContent ?? 0);
				const midi = (octave + 1) * 12 + stepMap[step] + alter;
				if (!Number.isInteger(midi) || midi < 0 || midi > 127) throw new Error('Invalid MusicXML pitch.');
				if (events.length >= 20_000) throw new Error('MusicXML file has too many notes.');
				events.push({midi: [midi], startBeat: previousStart, durationBeats: duration,
					label: midiToWestern(midi), velocity: 0.8});
			}
			beat = end;
		}
		totalBeats = Math.max(totalBeats, end);
	}
	return { events: events.sort((a, b) => a.startBeat - b.startBeat), totalBeats };
}
