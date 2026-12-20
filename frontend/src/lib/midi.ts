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

export function exportEventsToMidi(events: NoteEvent[], bpm = 110, transpose = 0): Blob {
	const ppq = 480;
	const mpq = Math.round(60_000_000 / Math.max(40, Math.min(240, bpm)));

	// Prevent overlapping identical-pitch notes from cutting each other short
	const sorted = [...events].sort((a, b) => a.startBeat - b.startBeat);
	const rawMessages: { tick: number; bytes: number[]; order: number }[] = [];
	const activeEnd = new Map<number, { tick: number; bytes: number[]; order: number }>();

	for (const ev of sorted) {
		const startTick = Math.round(ev.startBeat * ppq);
		const endTick = Math.max(startTick + 30, Math.round((ev.startBeat + ev.durationBeats) * ppq));
		const vel = Math.round(Math.max(1, Math.min(127, ev.velocity * 115)));
		for (const m of new Set(ev.midi)) {
			const note = clampMidi(m + transpose);
			const prevEnd = activeEnd.get(note);
			if (prevEnd !== undefined && prevEnd.tick > startTick) prevEnd.tick = startTick;
			rawMessages.push({ tick: startTick, bytes: [0x90, note, vel], order: 1 });
			const off = { tick: endTick, bytes: [0x80, note, 0], order: 0 };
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

	let prevTick = 0;
	for (const msg of rawMessages) {
		const delta = Math.max(0, msg.tick - prevTick);
		prevTick = msg.tick;
		track.push(...writeVarLen(delta), ...msg.bytes);
	}
	track.push(0x00, 0xff, 0x2f, 0x00);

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
export function parseMidiBuffer(buffer: ArrayBuffer): { events: NoteEvent[]; bpm: number; totalBeats: number } {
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
	let bpm = 110;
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
			continue;
		}

		let tick = 0;
		let runningStatus = 0;
		const openNotes = new Map<string, { startTick: number; velocity: number }>();

		while (offset < trackEnd) {
			tick += readVarLen(trackEnd);
			if (offset >= trackEnd) break;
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
					if (mpq > 0) bpm = Math.round(60_000_000 / mpq);
				}
				offset += len;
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
				openNotes.set(key, { startTick: tick, velocity: d2 / 127 });
			} else if (msgType === 0x80 || (msgType === 0x90 && d2 === 0)) {
				const open = openNotes.get(key);
				if (open) {
					if (rawNotes.length >= 20_000) throw new Error("MIDI file has too many notes.");
					rawNotes.push({
						midi: Math.max(0, Math.min(127, d1)),
						startTick: open.startTick,
						endTick: Math.max(open.startTick + ppq / 16, tick),
						velocity: Math.max(0.05, open.velocity)
					});
					openNotes.delete(key);
				}
			}
		}
		offset = trackEnd;
	}

	rawNotes.sort((a, b) => a.startTick - b.startTick || a.midi - b.midi);

	// Group truly simultaneous notes (within 1 tick tolerance) into chords
	const events: NoteEvent[] = [];
	const groupTol = 1;
	for (const n of rawNotes) {
		const startBeat = n.startTick / ppq;
		const durBeat = Math.max(0.0625, (n.endTick - n.startTick) / ppq);
		const last = events[events.length - 1];
		if (last && Math.abs(last.startBeat * ppq - n.startTick) <= groupTol) {
			if (!last.midi.includes(n.midi)) last.midi.push(n.midi);
			last.durationBeats = Math.max(last.durationBeats, durBeat);
			last.label = `[${last.midi.map(midiToWestern).join(' ')}]`;
		} else {
			events.push({
				midi: [n.midi],
				startBeat,
				durationBeats: durBeat,
				label: midiToWestern(n.midi),
				velocity: n.velocity
			});
		}
	}

	const totalBeats = events.reduce((max, ev) => Math.max(max, ev.startBeat + ev.durationBeats), 0);
	return { events, bpm: Math.max(40, Math.min(240, bpm)), totalBeats };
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
	let divisions = 1;
	const events: NoteEvent[] = [];
	let beat = 0;

	const nodes = doc.querySelectorAll('attributes > divisions, note');
	for (const el of nodes) {
		if (el.tagName === 'divisions') {
			const val = parseFloat(el.textContent ?? '1');
			if (Number.isFinite(val) && val > 0) divisions = val;
			continue;
		}
		if (el.querySelector('rest')) {
			const d = parseFloat(el.querySelector('duration')?.textContent ?? '1');
			if (!Number.isFinite(d) || d < 0 || d / divisions > 1000) throw new Error("Invalid MusicXML duration.");
			beat += Math.max(0.125, d / divisions);
			continue;
		}
		const step = el.querySelector('pitch > step')?.textContent?.trim();
		const octave = parseInt(el.querySelector('pitch > octave')?.textContent ?? '4', 10);
		const alter = parseInt(el.querySelector('pitch > alter')?.textContent ?? '0', 10);
		if (!step || !Object.prototype.hasOwnProperty.call(stepMap, step)) continue;
		if (!Number.isFinite(octave) || !Number.isFinite(alter)) throw new Error("Invalid MusicXML pitch.");
		const midi = clampMidi((octave + 1) * 12 + stepMap[step] + alter);
		const d = parseFloat(el.querySelector('duration')?.textContent ?? '1');
		if (!Number.isFinite(d) || d < 0 || d / divisions > 1000) throw new Error("Invalid MusicXML duration.");
		if (events.length >= 20_000) throw new Error("MusicXML file has too many notes.");
		const durBeat = Math.max(0.125, d / divisions);
		const isChord = Boolean(el.querySelector('chord'));
		if (isChord && events.length > 0) {
			const last = events[events.length - 1];
			if (!last.midi.includes(midi)) last.midi.push(midi);
			last.label = `[${last.midi.map(midiToWestern).join(' ')}]`;
		} else {
			events.push({
				midi: [midi],
				startBeat: beat,
				durationBeats: durBeat,
				label: midiToWestern(midi),
				velocity: 0.8
			});
			beat += durBeat;
		}
	}

	return { events, totalBeats: beat };
}
