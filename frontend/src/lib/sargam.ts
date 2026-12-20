import { base } from '$app/paths';

export const WESTERN_NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'] as const;

export const SARGAM_SWARA_NAMES = ['Sa', 're', 'Re', 'ga', 'Ga', 'Ma', 'Ma#', 'Pa', 'dha', 'Dha', 'ni', 'Ni'] as const;

const BASE_PC: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

/**
 * Convert Western note tokens (e.g. `C4 F#4 Bb3`) inside a notation string
 * into Studio-compatible Indian Sargam notation relative to `rootMidi`.
 */
export function convertWesternTokensToSargam(token: string, rootMidi: number): string {
	return token.replace(/([A-G])([#b]?)(-?\d+)/g, (_m, letter: string, acc: string, octS: string) => {
		let pc = BASE_PC[letter] ?? 0;
		if (acc === '#') pc += 1;
		if (acc === 'b') pc -= 1;
		const midi = (parseInt(octS, 10) + 1) * 12 + pc;
		const rel = midi - rootMidi;
		const name = SARGAM_SWARA_NAMES[((rel % 12) + 12) % 12];
		const octDiff = Math.floor(rel / 12);
		if (octDiff < 0) return '.'.repeat(Math.abs(octDiff)) + name;
		if (octDiff > 0) return name + "'".repeat(octDiff);
		return name;
	});
}

export interface StudioSharePayload {
	notes: string;
	bpm: number;
	instrument: string;
	transpose?: number;
	sargamRoot?: number;
}

/** Build a Studio `#score=` URL safe for any Unicode notation content. */
export function buildStudioShareLink(payload: StudioSharePayload): string {
	if (typeof btoa === 'undefined') return `${base}/studio/`;
	try {
		const encoded = btoa(
			unescape(
				encodeURIComponent(
					JSON.stringify({
						n: payload.notes,
						b: payload.bpm,
						i: payload.instrument,
						t: payload.transpose ?? 0,
						r: payload.sargamRoot ?? 60
					})
				)
			)
		);
		return `${base}/studio/#score=${encoded}`;
	} catch {
		return `${base}/studio/`;
	}
}
