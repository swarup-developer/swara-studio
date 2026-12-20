<script lang="ts">
	import { midiToWestern, midiToSargam } from '$lib/parser';

	const MIN_MIDI = 48; // C3
	const MAX_MIDI = 84; // C6
	const IS_BLACK = (m: number) => [1, 3, 6, 8, 10].includes(m % 12);

	let {
		labelMode = 'western',
		sargamRootMidi = 60,
		activeNotes = new Set<number>(),
		onPlayNote
	}: {
		labelMode?: 'western' | 'sargam' | 'both';
		sargamRootMidi?: number;
		activeNotes?: Set<number>;
		onPlayNote: (midi: number) => void;
	} = $props();

	let lastPointerMidi: number | null = null;
	let lastPointerAt = 0;

	// Build keys in chromatic DOM order so Tab/screen-reader navigation moves C3 -> C#3 -> D3 -> ...
	const chromaticKeys = $derived.by(() => {
		let totalWhites = 0;
		for (let m = MIN_MIDI; m <= MAX_MIDI; m++) {
			if (!IS_BLACK(m)) totalWhites += 1;
		}
		const keys: { midi: number; isBlack: boolean; leftPct: number }[] = [];
		let whiteIdx = 0;
		for (let m = MIN_MIDI; m <= MAX_MIDI; m++) {
			if (!IS_BLACK(m)) {
				keys.push({ midi: m, isBlack: false, leftPct: 0 });
				whiteIdx += 1;
			} else {
				keys.push({ midi: m, isBlack: true, leftPct: (whiteIdx / totalWhites) * 100 });
			}
		}
		return keys;
	});

	function formatLabel(midi: number, isBlack: boolean): string {
		const w = isBlack ? midiToWestern(midi).replace(/\d/, '') : midiToWestern(midi);
		const s = midiToSargam(midi, sargamRootMidi);
		if (labelMode === 'sargam') return s;
		if (labelMode === 'both') return `${w}\n${s}`;
		return w;
	}

	function handlePointerDown(e: PointerEvent, midi: number) {
		e.preventDefault();
		lastPointerMidi = midi;
		lastPointerAt = performance.now();
		onPlayNote(midi);
	}

	function handleClick(midi: number) {
		// Prevent double trigger when pointerdown already fired, while supporting switch/voice control clicks
		if (lastPointerMidi === midi && performance.now() - lastPointerAt < 400) {
			return;
		}
		onPlayNote(midi);
	}
</script>

<div id="keyboard" class="keyboard-scroll" role="group" aria-label="Interactive playable keyboard from C3 to C6">
	<div class="piano-keys">
		{#each chromaticKeys as key (key.midi)}
			<button
				type="button"
				class={key.isBlack ? 'key-black' : 'key-white'}
				class:active={activeNotes.has(key.midi)}
				style:left={key.isBlack ? `${key.leftPct}%` : undefined}
				aria-label={`${midiToWestern(key.midi)} (${midiToSargam(key.midi, sargamRootMidi)})`}
				onpointerdown={(e) => handlePointerDown(e, key.midi)}
				onclick={() => handleClick(key.midi)}
			>
				{formatLabel(key.midi, key.isBlack)}
			</button>
		{/each}
	</div>
</div>

<style>
	.keyboard-scroll {
		overflow-x: auto;
		padding: 0.25rem 0 0.5rem;
	}
	.piano-keys {
		position: relative;
		display: flex;
		height: 158px;
		min-width: 720px;
		user-select: none;
	}
	.key-white {
		flex: 1 1 0;
		height: 100%;
		background: var(--white-key);
		color: #16181f;
		border: 1px solid #4d556b;
		border-radius: 0 0 6px 6px;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		align-items: center;
		padding: 0.35rem 0.1rem;
		font-size: 0.68rem;
		font-weight: 700;
		white-space: pre-line;
		cursor: pointer;
		position: relative;
		z-index: 1;
	}
	.key-white:focus-visible {
		z-index: 3;
		outline-offset: -3px;
	}
	.key-white.active {
		background: var(--white-key-active);
		color: #000000;
		border-width: 2px;
		border-color: var(--focus);
	}
	.key-black {
		position: absolute;
		top: 0;
		width: 2.7%;
		height: 60%;
		background: var(--black-key);
		color: #ffffff;
		border: 1px solid #000000;
		border-radius: 0 0 5px 5px;
		z-index: 2;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		align-items: center;
		padding: 0.25rem 0.05rem;
		font-size: 0.56rem;
		font-weight: 700;
		white-space: pre-line;
		cursor: pointer;
		transform: translateX(-50%);
	}
	.key-black:focus-visible {
		z-index: 4;
		outline-offset: -2px;
	}
	.key-black.active {
		background: var(--black-key-active);
		color: #000000;
		border: 2px solid var(--focus);
	}
</style>
