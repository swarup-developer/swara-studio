<script lang="ts">
	import { onDestroy } from 'svelte';
	import { StudioAudioEngine } from '$lib/audio';
	import { DEMO_PRESETS, parseScore } from '$lib/parser';

	const demo = DEMO_PRESETS['midnight-grand'];
	const score = parseScore(demo.notes);
	const audio = new StudioAudioEngine(score.events.flatMap(event => event.midi));
	const secondsPerBeat = 60 / demo.bpm;
	const duration = score.totalBeats * secondsPerBeat + 1;
	let playback = $state<'idle' | 'loading' | 'playing' | 'error'>('idle');
	let message = $state('');
	let progress = $state(0);
	let generation = 0;
	let timer: ReturnType<typeof setInterval> | undefined;

	function stop() {
		generation++;
		clearInterval(timer);
		audio.stopAll();
		progress = 0;
		playback = 'idle';
		message = 'Demo stopped.';
	}

	async function play() {
		const request = ++generation;
		playback = 'loading';
		progress = 0;
		message = 'Loading the grand piano…';
		try {
			const ctx = audio.ensureContext();
			await ctx.resume();
			if (request !== generation) return;
			await audio.selectInstrument(demo.instrument, true);
			if (request !== generation) return;
			if (!audio.hasLoaded(demo.instrument)) throw new Error('Piano unavailable');
			const start = ctx.currentTime + 0.08;
			for (const event of score.events) {
				for (const note of event.midi) {
					audio.playNote(note, {
						time: start + event.startBeat * secondsPerBeat,
						duration: event.durationBeats * secondsPerBeat,
						velocity: event.velocity
					});
				}
			}
			playback = 'playing';
			message = 'Playing Midnight Grand.';
			timer = setInterval(() => {
				progress = Math.max(0, Math.min(1, (ctx.currentTime - start) / duration));
				if (progress >= 1) {
					clearInterval(timer);
					playback = 'idle';
					message = 'Demo finished.';
				}
			}, 100);
		} catch {
			if (request !== generation) return;
			stop();
			playback = 'error';
			message = 'The piano could not load. Check your connection and try again.';
		}
	}

	onDestroy(() => {
		stop();
		void audio.ctx?.close();
	});
</script>

<svelte:head>
	<title>Swara Studio — Hear your notes come alive</title>
</svelte:head>

<main>
	<div class="hero">
		<svg class="melody" viewBox="0 0 320 76" fill="none" aria-hidden="true">
			<defs>
				<linearGradient id="staff">
					<stop stop-color="currentColor" stop-opacity="0"/>
					<stop offset=".5" stop-color="currentColor" stop-opacity=".55"/>
					<stop offset="1" stop-color="currentColor" stop-opacity="0"/>
				</linearGradient>
			</defs>
			<g stroke="url(#staff)">
				{#each [0, 8, 16, 24, 32] as y}
					<path transform="translate(0 {y})" d="M0 22C104 60 216 -16 320 22"/>
				{/each}
			</g>
			<g fill="currentColor">
				<path d="M103 54V21l39-7v32h-2V22l-35 6v26Z"/>
				<ellipse cx="98" cy="54" rx="7" ry="5" transform="rotate(-25 98 54)"/>
				<ellipse cx="135" cy="46" rx="7" ry="5" transform="rotate(-25 135 46)"/>
				<path d="M181 34V2h2c1 9 14 10 9 24-1-9-6-10-9-12v20Z"/>
				<ellipse cx="176" cy="34" rx="7" ry="5" transform="rotate(-25 176 34)"/>
				<path d="M222 43V11h2v32Z"/>
				<ellipse cx="217" cy="43" rx="7" ry="5" transform="rotate(-25 217 43)"/>
			</g>
		</svg>
		<h1>Hear your notes <em>come alive.</em></h1>
		<p class="lead">Write in Western notes or Indian Sargam. Play your melody on piano, flute or sitar in your browser.</p>
		<div class="player">
			<button
				type="button"
				class="btn btn-primary"
				aria-describedby="demo-title"
				onclick={() => playback === 'playing' || playback === 'loading' ? stop() : void play()}
			>
				<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" fill="currentColor">
					{#if playback === 'playing' || playback === 'loading'}
						<rect x="4" y="4" width="16" height="16" rx="2" />
					{:else}
						<path d="M5 3 Q5 1 7 2 L22 11 Q23 12 22 13 L7 22 Q5 23 5 21Z" />
					{/if}
				</svg>
				{playback === 'loading' ? 'Cancel' : playback === 'playing' ? 'Stop demo' : playback === 'error' ? 'Retry demo' : 'Play demo'}
			</button>
			<div class="track">
				<span id="demo-title">Midnight Grand</span>
				<span class="length">Piano · {#if playback === 'playing'}{Math.floor(progress * duration)} / {/if}{Math.round(duration)} seconds</span>
				<div class="rail" aria-hidden="true"><div style:width={`${progress * 100}%`}></div></div>
			</div>
		</div>
		<p role="status">{message}</p>
	</div>
</main>

<style>
	main {
		flex: 1;
		display: grid;
		place-items: center;
		background: radial-gradient(ellipse at 50% 42%, color-mix(in srgb, var(--accent) 6%, transparent), transparent 62%);
	}
	.hero { width: min(92%, 68rem); padding: clamp(2rem, 8vh, 6rem) 0; text-align: center; }
	.melody { width: min(19rem, 80%); color: var(--accent-strong); margin-bottom: 1rem; }
	h1 { margin: 0; font: 500 clamp(2.5rem, 6.6vw, 5.5rem)/1.08 Georgia, serif; letter-spacing: -.045em; text-wrap: balance; }
	em { color: var(--accent-strong); }
	.lead { max-width: 31em; margin: 1.4rem auto 2rem; font-size: 1.125rem; line-height: 1.65; color: var(--text-muted); text-wrap: balance; }
	.player {
		width: fit-content;
		max-width: 100%;
		margin: auto;
		padding: .85rem 1.4rem .85rem .85rem;
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 2.75rem;
		box-shadow: var(--shadow);
		display: flex;
		justify-content: center;
		gap: 1.2rem;
		flex-wrap: wrap;
		align-items: center;
	}
	[role='status'] { min-height: 1.5em; margin: 1rem 0 0; }
	.player button { display: inline-flex; gap: .65rem; align-items: center; justify-content: center; border-radius: 99px; min-height: 54px; min-width: 9.6rem; padding: .85rem 1.3rem; }
	.track { min-width: min(10rem, 100%); font-variant-numeric: tabular-nums; display: grid; gap: .14rem; font-size: .96rem; font-weight: 650; text-align: left; }
	.length, [role='status'] { color: var(--text-muted); font-size: .85rem; font-weight: 400; }
	.rail { height: 5px; overflow: hidden; border-radius: 5px; background: var(--border); margin-top: .2rem; }
	.rail div { height: 100%; background: var(--accent); }
	:global(html[data-theme='high-contrast']) main { background: var(--bg); }
	:global(html[data-theme='light']) button { background: var(--accent-strong); }
	@media (max-width: 28rem) {
		.player { border-radius: 1.5rem; padding: 1rem; flex-direction: column; gap: .75rem; }
		.track { text-align: center; }
	}
</style>
