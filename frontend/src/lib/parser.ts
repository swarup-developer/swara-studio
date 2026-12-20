export interface NoteEvent {
	midi: number[];
	startBeat: number;
	durationBeats: number;
	label: string;
	velocity: number;
}

export interface ParsedScore {
	events: NoteEvent[];
	totalBeats: number;
	unknown: string[];
}

export interface DemoPreset {
	bpm: number;
	instrument: string;
	notes: string;
}

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const SARGAM_NAMES = ['Sa', 're', 'Re', 'ga', 'Ga', 'Ma', 'Ma#', 'Pa', 'dha', 'Dha', 'ni', 'Ni'];

export function clampMidi(midi: number): number {
	return Math.max(0, Math.min(127, Math.round(midi)));
}

export function midiToWestern(midi: number): string {
	const safe = clampMidi(midi);
	const octave = Math.floor(safe / 12) - 1;
	return `${NOTE_NAMES[((safe % 12) + 12) % 12]}${octave}`;
}

export function midiToSargam(midi: number, rootMidi = 60): string {
	const diff = clampMidi(midi) - rootMidi;
	const semi = ((diff % 12) + 12) % 12;
	const oct = Math.floor(diff / 12);
	let label = SARGAM_NAMES[semi];
	if (oct < 0) label = '.'.repeat(Math.abs(oct)) + label;
	if (oct > 0) label = label + "'".repeat(oct);
	return label;
}

export function parseWestern(token: string, defaultOctave = 4): number | null {
	const m = token.match(/^([A-Ga-g])([#b♯♭]*)(-?\d+)?$/);
	if (!m) return null;
	const baseMap: Record<string, number> = { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 };
	let semi = baseMap[m[1].toLowerCase()];
	for (const ch of m[2] ?? '') {
		if (ch === '#' || ch === '♯') semi += 1;
		if (ch === 'b' || ch === '♭') semi -= 1;
	}
	const octave = m[3] !== undefined ? parseInt(m[3], 10) : defaultOctave;
	const midi = (octave + 1) * 12 + semi;
	return midi >= 0 && midi <= 127 ? midi : null;
}

export function parseSargam(token: string, rootMidi = 60): number | null {
	let s = token;
	let octShift = 0;
	while (s.startsWith('.') || s.startsWith('_')) {
		octShift -= 12;
		s = s.slice(1);
	}
	while (s.endsWith("'") || s.endsWith('^') || s.endsWith('’')) {
		octShift += 12;
		s = s.slice(0, -1);
	}
	const map: Record<string, number> = {
		"सा": 0, "रे": 2, "ग": 4, "गा": 4, "म": 5, "मा": 5, "प": 7, "पा": 7, "ध": 9, "धा": 9, "नि": 11, "नी": 11,
		Sa: 0, SA: 0, sa: 0, S: 0, s: 0,
		re: 1, r: 1, 'Re-': 1, 'R-': 1,
		Re: 2, RE: 2, R: 2,
		ga: 3, g: 3, 'Ga-': 3, 'G-': 3,
		Ga: 4, GA: 4, G: 4,
		Ma: 5, ma: 5, m: 5, M: 5,
		'Ma#': 6, 'ma#': 6, MA: 6, 'M#': 6, 'm#': 6,
		Pa: 7, PA: 7, pa: 7, P: 7, p: 7,
		dha: 8, d: 8, 'Dha-': 8, 'D-': 8,
		Dha: 9, DHA: 9, D: 9,
		ni: 10, n: 10, 'Ni-': 10, 'N-': 10,
		Ni: 11, NI: 11, N: 11
	};
	if (!Object.prototype.hasOwnProperty.call(map, s)) return null;
	const midi = rootMidi + map[s] + octShift;
	return midi >= 0 && midi <= 127 ? midi : null;
}

function stripInlineComment(line: string): string {
	const trimmed = line.trim();
	if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith('//')) return '';
	const idx = trimmed.indexOf('//');
	return idx >= 0 ? trimmed.slice(0, idx).trim() : trimmed;
}

function tokenize(input: string): string[] {
	const tokens: string[] = [];
	for (const rawLine of input.split(/\r?\n/)) {
		const line = stripInlineComment(rawLine);
		if (!line) continue;
		let i = 0;
		while (i < line.length) {
			const c = line[i];
			if (/\s/.test(c) || c === '|' || c === ',') {
				i += 1;
				continue;
			}
			if (c === '[') {
				let chord = '[';
				let closed = false;
				i += 1;
				while (i < line.length) {
					chord += line[i];
					if (line[i] === ']') {
						closed = true;
						i += 1;
						break;
					}
					i += 1;
				}
				if (closed && line[i] === ':') {
					while (i < line.length && !/[\s|,]/.test(line[i])) {
						chord += line[i];
						i += 1;
					}
				}
				tokens.push(chord);
			} else {
				let tok = '';
				while (i < line.length && !/[\s|,[]/.test(line[i])) {
					tok += line[i];
					i += 1;
				}
				if (tok) tokens.push(tok);
			}
		}
	}
	return tokens;
}

export function parseScore(input: string, defaultOctave = 4, sargamRootMidi = 60): ParsedScore {
	const events: NoteEvent[] = [];
	const unknown: string[] = [];
	let beat = 0;
	let end = 0;
	let velocity: number | undefined;

	const tokens = tokenize(input);
	const indian = tokens.flatMap(t => t.split(/[\s\[\]:]+/)).some(t => parseSargam(t, sargamRootMidi) !== null && parseWestern(t, defaultOctave) === null);
	const parseNote = (t: string) => indian ? parseSargam(t, sargamRootMidi) ?? parseWestern(t, defaultOctave) : parseWestern(t, defaultOctave) ?? parseSargam(t, sargamRootMidi);
	for (const raw of tokens) {
		// @beat positions overlapping voices. !velocity affects only the next event.
		if (raw.startsWith('@') || raw.startsWith('!')) {
			const value = Number(raw.slice(1));
			if (raw.length < 2 || !Number.isFinite(value) || value < 0) unknown.push(raw);
			else if (raw.startsWith('@') && value <= 1e8) {
				end = Math.max(end, beat);
				beat = value;
			} else if (raw.startsWith('!') && value > 0 && value <= 1) velocity = value;
			else unknown.push(raw);
			continue;
		}
		const noteVelocity = velocity;
		velocity = undefined;
		const lastColon = raw.lastIndexOf(':');
		let body = raw;
		let duration = 1;
		if (lastColon > 0) {
			const durStr = raw.slice(lastColon + 1);
			const maybeDur = Number(durStr);
			if (!Number.isFinite(maybeDur) || maybeDur <= 0 || maybeDur > 1e8) {
				unknown.push(`${raw} (bad duration)`);
				continue;
			} else {
				body = raw.slice(0, lastColon);
				duration = maybeDur;
			}
		}

		if (body === '-' || body === '_' || body.toLowerCase() === 'rest' || body === 'R0') {
			beat += duration;
			continue;
		}

		if (body.startsWith('[') && body.endsWith(']')) {
			const parts = body.slice(1, -1).trim().split(/\s+/).filter(Boolean);
			if (parts.length === 0) {
				unknown.push(`${raw} (empty chord)`);
				continue;
			}
			const chordMidi: number[] = [];
			for (const p of parts) {
				const m = parseNote(p);
				if (m !== null) {
					if (!chordMidi.includes(m)) chordMidi.push(m);
				} else {
					unknown.push(p);
				}
			}
			if (chordMidi.length) {
				events.push({
					midi: chordMidi,
					startBeat: beat,
					durationBeats: duration,
					label: body,
					velocity: noteVelocity ?? 0.78
				});
				beat += duration;
			}
			continue;
		}

		if (body.startsWith('[')) {
			unknown.push(`${raw} (unclosed bracket)`);
			continue;
		}

		const midi = parseNote(body);
		if (midi !== null) {
			events.push({
				midi: [midi],
				startBeat: beat,
				durationBeats: duration,
				label: body,
				velocity: noteVelocity ?? 0.84
			});
			beat += duration;
		} else {
			unknown.push(raw);
		}
	}

	return { events: events.sort((a, b) => a.startBeat - b.startBeat), totalBeats: Math.max(end, beat), unknown };
}

export function eventsToNotationText(events: NoteEvent[], totalBeats = 0): string {
	const tokens: string[] = [];
	let cursor = 0;
	let end = 0;
	function rest(gap: number) {
		if (gap > 1e-9) tokens.push(gap === 1 ? '-' : `-:${Number(gap.toFixed(10))}`);
	}
	for (const ev of events) {
		if (ev.startBeat < cursor - 1e-9) tokens.push(`@${ev.startBeat}`);
		else rest(ev.startBeat - cursor);
		const chord = ev.midi.length > 1;
		const body = chord ? `[${ev.midi.map(midiToWestern).join(' ')}]` : midiToWestern(ev.midi[0]);
		if (ev.velocity !== (chord ? 0.78 : 0.84)) tokens.push(`!${ev.velocity}`);
		tokens.push(ev.durationBeats === 1 ? body : `${body}:${ev.durationBeats}`);
		cursor = ev.startBeat + ev.durationBeats;
		end = Math.max(end, cursor);
	}
	if (totalBeats > end) rest(totalBeats - cursor);
	return tokens.join(' ');
}

export type PastedNotationKind = 'western' | 'sargam' | 'numbered' | 'drum' | 'empty';

export interface PastedNotesResult {
	text: string;
	kind: PastedNotationKind;
	bpm?: number;
	noteCount: number;
	converted: boolean;
}

const DEVANAGARI_SARGAM: Record<string, string> = {
	'सा': 'Sa', 'रे': 'Re', 'ग': 'Ga', 'गा': 'Ga', 'म': 'Ma', 'मा': 'Ma',
	'प': 'Pa', 'पा': 'Pa', 'ध': 'Dha', 'धा': 'Dha', 'नि': 'Ni', 'नी': 'Ni'
};
const NUMBER_TO_SARGAM = ['Sa', 'Re', 'Ga', 'Ma', 'Pa', 'Dha', 'Ni'];
const NUMBER_SHARP_SARGAM = ['re', 'Ga', 'Ma', 'Ma#', 'dha', 'Ni', 'Sa'];
const PASTED_METADATA_LINE = /^\s*(title|song|movie|film|singer|artist|album|bpm|tempo|key|scale|track|notes?)\s*[:=\-–]/i;

function extractBpm(text: string): number | undefined {
	const match = text.match(/\b(?:bpm|tempo)\s*[:=]?\s*(\d{2,3})\b/i) ?? text.match(/\b(\d{2,3})\s*bpm\b/i);
	if (!match) return undefined;
	const value = Number(match[1]);
	return value >= 40 && value <= 240 ? value : undefined;
}

function pastedTokens(text: string): string[] {
	const tokens: string[] = [];
	let i = 0;
	const isSep = (c: string) => /\s/.test(c) || c === ',' || c === ';' || c === '|' || c === '।' || c === '→' || c === '/' || c === '(' || c === ')';
	while (i < text.length) {
		const c = text[i];
		if (isSep(c)) { i++; continue; }
		if (c === '[') {
			let tok = '[';
			i++;
			while (i < text.length && text[i] !== ']') { tok += text[i]; i++; }
			if (i < text.length) { tok += ']'; i++; }
			if (text[i] === ':') {
				while (i < text.length && !isSep(text[i])) { tok += text[i]; i++; }
			}
			tokens.push(tok);
			continue;
		}
		let tok = '';
		while (i < text.length && !isSep(text[i]) && text[i] !== '[' && text[i] !== ']') { tok += text[i]; i++; }
		if (tok) tokens.push(tok);
	}
	return tokens;
}

function convertNumberBase(base: string): string | null {
	const m = base.match(/^([.．_]*)([#]?)([1-7])([#]?)(['’^]*)$/);
	if (!m) return null;
	const lower = m[1].replace(/[．_]/g, '.');
	const upper = m[5].replace(/[’^]/g, "'");
	const idx = Number(m[3]) - 1;
	const sharp = (m[2] || m[4]) === '#';
	if (sharp && idx === 6) return `${lower}Sa'${upper}`;
	const name = sharp ? NUMBER_SHARP_SARGAM[idx] : NUMBER_TO_SARGAM[idx];
	return `${lower}${name}${upper}`;
}

/**
 * Clean and auto-detect pasted song notes (Western, Sargam, Devanagari or 1-7 numbers)
 * and convert them into playable Studio notation. Non-note text is ignored.
 */
export function analyzePastedNotes(input: string): PastedNotesResult {
	const source = input ?? '';
	const drum = source.match(/^\/\/ Drum Pattern \((\d+) BPM\)/);
	if (drum) {
		const value = Number(drum[1]);
		return { text: source, kind: 'drum', bpm: value >= 40 && value <= 240 ? value : undefined, noteCount: 0, converted: false };
	}
	const bpm = extractBpm(source);
	let sawNumber = false;
	let sawDevanagari = false;
	let sargamCount = 0;
	let westernCount = 0;
	let changed = false;

	const handle = (rawToken: string): string | null => {
		const hadLeadingQuote = /^["'“”‘’]/.test(rawToken);
		let t = rawToken.replace(/^["'“”‘’.,;!?]+/, '').replace(/[.,;!?]+$/, '');
		// Trailing apostrophes are octave marks in Sargam and numbered notes (Sa', 1').
		// Remove them only when they close a quoted token such as 'Sa'.
		if (hadLeadingQuote) t = t.replace(/["'“”‘’]+$/, '');
		else t = t.replace(/["“”]+$/, '');
		if (!t) return null;
		if (t === '-' || t === '_' || t === '–' || t === '—') return '-';
		if (/^rest$/i.test(t)) return '-';
		if (t.startsWith('@')) return /^@\d+(\.\d+)?$/.test(t) ? t : null;
		if (t.startsWith('!')) return /^!\d*\.?\d+$/.test(t) ? t : null;
		let base = t;
		let duration = '';
		const colon = t.lastIndexOf(':');
		if (colon > 0) {
			const d = t.slice(colon + 1);
			if (!/^\d*\.?\d+$/.test(d)) return null;
			base = t.slice(0, colon);
			duration = `:${d}`;
		}
		if (base.startsWith('[') && base.endsWith(']')) {
			const inner = base.slice(1, -1).trim().split(/\s+/).filter(Boolean);
			const parts = inner.map(handle).filter((x): x is string => !!x);
			if (!parts.length) return null;
			return `[${parts.join(' ')}]${duration}`;
		}
		const deva = DEVANAGARI_SARGAM[base];
		if (deva) { sawDevanagari = true; changed = true; return deva + duration; }
		const numbered = convertNumberBase(base);
		if (numbered) { sawNumber = true; changed = true; return numbered + duration; }
		const western = parseWestern(base) !== null;
		const sargam = parseSargam(base) !== null;
		if (western) { westernCount++; return base + duration; }
		if (sargam) { sargamCount++; return base + duration; }
		return null;
	};

	const out: string[] = [];
	for (const line of source.split(/\r?\n/)) {
		if (PASTED_METADATA_LINE.test(line)) continue;
		const code = line.replace(/\/\/.*$/, '');
		if (!code.trim()) continue;
		for (const token of pastedTokens(code)) {
			const converted = handle(token);
			if (converted) out.push(converted);
		}
	}
	const text = out.join(' ');
	const noteCount = parseScore(text).events.length;
	let kind: PastedNotationKind = 'empty';
	if (noteCount > 0) {
		if (sawNumber) kind = 'numbered';
		else if (sawDevanagari) kind = 'sargam';
		else if (sargamCount > westernCount) kind = 'sargam';
		else if (westernCount > 0) kind = 'western';
		else kind = 'sargam';
	}
	return { text, kind, bpm, noteCount, converted: changed };
}

export const DEMO_PRESETS: Record<string, DemoPreset> = {
	'morning-raag': {
		bpm: 96,
		instrument: 'splendid-grand',
		notes: `# Original Morning Raag (Sargam)
Sa:1.5 Re:0.5 Ga:1 Ma:1 | Pa:2 Dha:1 Pa:1
Ma:1 Ga:1 Re:1 Sa:1 | .Ni:1.5 .Dha:0.5 .Ni:1 Sa:2
Ga:1 Pa:1 Ni:1 Sa':1.5 | Ni:0.5 Dha:1 Pa:2
Ma:1 Ga:1 Re:1 .Ni:1 | Sa:3 -`
	},
	'midnight-grand': {
		bpm: 108,
		instrument: 'splendid-grand',
		notes: `# Original Midnight Grand (Western + Chords)
[C3 G3 E4]:2 D4:1 C4:1 | [A2 E3 C4]:2 B3:1 A3:1
[F2 C3 A3]:2 G3:1 F3:1 | [G2 D3 B3]:2 A3:1 B3:1
[C3 G3 E4]:1.5 G4:0.5 E4:1 D4:1 | [A2 E3 C4]:2 E4:1 C4:1
[F2 C3 A3]:1 C4:1 D4:1 E4:1 | [G2 D3 G4]:4`
	},
	'acoustic-breeze': {
		bpm: 120,
		instrument: 'guitar-nylon',
		notes: `# Original Acoustic Breeze (Nylon Guitar)
C4:0.5 E4:0.5 G4:0.5 B4:0.5 G4:0.5 E4:0.5 D4:0.5 G4:0.5
A3:0.5 C4:0.5 E4:0.5 A4:0.5 E4:0.5 C4:0.5 B3:0.5 E4:0.5
F3:0.5 A3:0.5 C4:0.5 F4:0.5 G3:0.5 B3:0.5 D4:0.5 G4:0.5
[C3 E4 G4]:3 -`
	},
	'sitar-alaap': { bpm: 84, instrument: 'sitar', notes: "Sa:2 Re:0.5 Ga:1 Ma#:1 | Pa:2 Dha:1 Ni:1 Sa':2 | Ni:1 Dha:1 Pa:2 Ma#:1 Ga:1 Re:1 Sa:3" },
	'bansuri-calm': {
		bpm: 82,
		instrument: 'pan-flute',
		notes: `# Original Evening Flute (Bansuri Vibe)
Pa:1.5 Dha:0.5 Pa:1 Ga:1 | Re:1 Ga:1 Sa:2
.Ni:1 Sa:1 Re:1 Ga:1 | Ma:1.5 Ga:0.5 Re:2
Ga:1 Pa:1 Dha:1 Sa':2 | Ni:1 Dha:1 Pa:2
Ma:1 Ga:1 Re:1 Sa:3`
	},
	'bollywood-masti': {
		bpm: 118,
		instrument: 'splendid-grand',
		notes: `# Original Bollywood Masti (Sargam Piano)
Sa:0.5 Sa:0.5 Re:0.5 Ga:0.5 Ga:0.5 Ma:0.5 Ga:1 | Pa:0.5 Pa:0.5 Ma:0.5 Ga:0.5 Re:0.5 Ga:0.5 Re:1
.Ni:0.5 .Ni:0.5 Sa:0.5 Re:0.5 Ga:0.5 Re:0.5 Sa:1 | Ga:0.5 Ma:0.5 Pa:0.5 Ma:0.5 Ga:0.5 Re:0.5 Sa:2`
	},
	'hollywood-theme': {
		bpm: 92,
		instrument: 'acoustic-grand',
		notes: `# Original Cinematic Theme (Piano)
[C3 G3 C4]:2 E4:1 D4:1 | [A2 E3 A3]:2 C4:1 B3:1
[F2 C3 F3]:2 A3:1 G3:1 | [G2 D3 G3]:1 B3:1 D4:1 G4:1
[C3 G3 E4]:2 D4:1 C4:1 | [A2 E3 C4]:2 B3:1 A3:1
[F2 C3 A3]:1 G3:1 A3:1 B3:1 | [C3 G3 C4]:4`
	}
};
