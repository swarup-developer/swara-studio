<script lang="ts">
	import { onMount } from 'svelte';
	import type { NoteEvent } from '$lib/parser';

	const MIN_MIDI = 48;
	const MAX_MIDI = 84;
	const IS_BLACK = (m: number) => [1, 3, 6, 8, 10].includes(m % 12);

	let {
		events = [],
		currentBeat = 0,
		transpose = 0,
		instrumentLabel = 'Concert Grand Piano',
		theme = 'dark'
	}: {
		events?: NoteEvent[];
		currentBeat?: number;
		transpose?: number;
		instrumentLabel?: string;
		theme?: string;
	} = $props();

	let canvas: HTMLCanvasElement | undefined = $state();
	let resizeTick = $state(0);

	onMount(() => {
		if (!canvas || typeof ResizeObserver === 'undefined') return;
		const ro = new ResizeObserver(() => {
			resizeTick += 1;
		});
		ro.observe(canvas);
		return () => ro.disconnect();
	});

	$effect(() => {
		// Track reactive props + resize counter
		void resizeTick;
		if (!canvas) return;
		const ctx = canvas.getContext('2d');
		if (!ctx) return;

		const evs = events;
		const beat = currentBeat;
		const tr = transpose;
		const highContrast = theme === 'high-contrast';

		const dpr = Math.min(window.devicePixelRatio || 1, 2);
		const width = canvas.clientWidth || 900;
		const height = canvas.clientHeight || 240;
		if (canvas.width !== Math.floor(width * dpr) || canvas.height !== Math.floor(height * dpr)) {
			canvas.width = Math.floor(width * dpr);
			canvas.height = Math.floor(height * dpr);
		}
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

		ctx.fillStyle = highContrast ? '#000000' : '#07090d';
		ctx.fillRect(0, 0, width, height);

		const range = MAX_MIDI - MIN_MIDI + 1;
		ctx.strokeStyle = highContrast ? 'rgba(255,255,255,0.22)' : 'rgba(255,255,255,0.06)';
		ctx.lineWidth = 1;
		for (let m = MIN_MIDI; m <= MAX_MIDI; m++) {
			if (m % 12 === 0) {
				const x = ((m - MIN_MIDI) / range) * width;
				ctx.beginPath();
				ctx.moveTo(x, 0);
				ctx.lineTo(x, height);
				ctx.stroke();
			}
		}

		const hitY = height - 6;
		ctx.fillStyle = highContrast ? '#ffd400' : '#f2b749';
		ctx.fillRect(0, hitY, width, 3);

		const beatsVisible = 6;
		const pxPerBeat = (hitY - 12) / beatsVisible;

		for (const ev of evs) {
			const startDelta = ev.startBeat - beat;
			const endDelta = ev.startBeat + ev.durationBeats - beat;
			if (endDelta < -0.5 || startDelta > beatsVisible + 1) continue;

			for (const rawMidi of ev.midi) {
				const midi = Math.max(MIN_MIDI, Math.min(MAX_MIDI, rawMidi + tr));
				const x = ((midi - MIN_MIDI) / range) * width;
				const w = Math.max(8, (width / range) * 0.9);
				const yBottom = hitY - startDelta * pxPerBeat;
				const yTop = hitY - endDelta * pxPerBeat;
				const h = Math.max(6, yBottom - yTop);
				const black = IS_BLACK(midi);
				const active = startDelta <= 0.05 && endDelta >= 0;

				ctx.fillStyle = highContrast
					? active
						? '#ffd400'
						: black
							? '#00f5ff'
							: '#ffffff'
					: active
						? '#ffcf70'
						: black
							? '#4fd1c5'
							: '#f2b749';
				ctx.beginPath();
				ctx.roundRect(x, yTop, w, h, 4);
				ctx.fill();
			}
		}
	});
</script>

<div class="visualizer-wrap">
	<canvas bind:this={canvas} width="900" height="240" aria-hidden="true"></canvas>
	<div class="visualizer-overlay" aria-hidden="true">
		<span>Beat {currentBeat.toFixed(1)}</span>
		<span>{instrumentLabel}</span>
	</div>
</div>

<style>
	.visualizer-wrap {
		position: relative;
		border-radius: 10px;
		overflow: hidden;
		border: 1px solid var(--border);
		background: #07090d;
	}
	canvas {
		display: block;
		width: 100%;
		height: 240px;
	}
	.visualizer-overlay {
		position: absolute;
		top: 0.5rem;
		left: 0.75rem;
		right: 0.75rem;
		display: flex;
		justify-content: space-between;
		font-size: 0.75rem;
		font-weight: 600;
		color: rgba(255, 255, 255, 0.78);
		pointer-events: none;
	}
</style>
