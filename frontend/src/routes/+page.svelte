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
		<div class="intro">
			<h1>Hear your notes <em>come alive.</em></h1>
			<p class="lead">Write a melody in Western notes or Indian Sargam. Hear it on a recorded grand piano, flute, or sitar, right in your browser.</p>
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
					<span class="length">Piano · {Math.round(duration)} seconds</span>
					<div class="rail" aria-hidden="true"><div style:width={`${progress * 100}%`}></div></div>
				</div>
			</div>
			<p role="status" class:sr-only={playback !== 'error' && playback !== 'loading'}>{message}</p>
		</div>

		<div class="art" aria-hidden="true">
			<div class="vinyl" class:spinning={playback === 'playing'}></div>
			<svg class="sleeve" viewBox="0 0 400 400" fill="none">
				<defs>
					<linearGradient id="sky" x2="0" y2="1">
						<stop stop-color="#101532"/><stop offset=".41" stop-color="#494975"/>
						<stop offset=".62" stop-color="#f59b66"/><stop offset="1" stop-color="#121930"/>
					</linearGradient>
					<linearGradient id="lake" x2="0" y2="1">
						<stop stop-color="#ae7577"/><stop offset=".32" stop-color="#464265"/><stop offset="1" stop-color="#0c142d"/>
					</linearGradient>
					<radialGradient id="glow"><stop stop-color="#ffe6ae" stop-opacity=".64"/><stop offset="1" stop-color="#ffa26c" stop-opacity="0"/></radialGradient>
				</defs>
				<path fill="url(#sky)" d="M0 0h400v400H0z"/>
				{#each Array(68) as _, i}
					<circle cx={(i * 137) % 400} cy={(i * i * 13 + 23) % 160} r={0.4 + (i % 4) / 5} fill="#ffedcc" opacity=".74"/>
				{/each}
				<circle cx="238" cy="177" r="152" fill="url(#glow)"/>
				<circle cx="238" cy="177" r="48" fill="#ffe8b2"/>
				<path fill="#685575" d="M0 177L50 144 112 191 146 177 196 210 276 172 306 180 400 120V258H0Z"/>
				<path fill="#35365b" d="M0 130Q42 153 88 190T179 222L219 245 341 172 400 188V264H0Z"/>
				<path fill="#161f3c" d="M0 184Q55 189 120 227L197 249H0ZM400 145Q351 183 314 211T241 249H400Z"/>
				<path fill="url(#lake)" d="M0 246H400V400H0z"/>
				{#each Array(30) as _, i}
					<path d={`M${232 - (i * 13 % 37)} ${249 + i * 3.7}h${7 + (i * 19 % 49)}`} stroke="#ffce92" stroke-width="1.6" opacity={0.9 - i / 36}/>
				{/each}
				<path d="M0 251Q120 282 200 400H0ZM400 264Q344 272 324 315T232 400H400Z" fill="#10162c"/>
				<path d="M0 322Q60 305 125 362T400 323V400H0Z" fill="#0b1125"/>
				<rect x="16" y="16" width="368" height="368" stroke="#ffe6bd" opacity=".55"/>
				<text x="200" y="358" text-anchor="middle" fill="#ffe6bd" font-size="17" letter-spacing="4" font-family="Georgia,serif">MIDNIGHT GRAND</text>
			</svg>
		</div>
	</div>
</main>

<style>
	main {
		flex: 1;
		display: grid;
		align-items: center;
		background: radial-gradient(ellipse at 78% 48%, color-mix(in srgb, #9869ac 14%, transparent), transparent 55%);
	}
	.hero {
		width: min(1160px, 88%);
		margin: 0 auto;
		padding: clamp(3rem, 9vh, 7rem) 0;
		display: grid;
		grid-template-columns: 1.08fr 1fr;
		gap: 6%;
		align-items: center;
	}
	h1 { margin: 0; font: 500 clamp(3.15rem, 5.5vw, 5.3rem)/1.04 Georgia, serif; letter-spacing: -0.048em; text-wrap: balance; }
	em { display: block; color: var(--accent-strong); }
	.lead { max-width: 29em; margin: 1.5rem 0 2rem; font-size: 1.12rem; line-height: 1.7; color: var(--text-muted); }
	.player { display: flex; gap: 1.4rem; flex-wrap: wrap; align-items: center; }
	.player button { display: inline-flex; gap: .65rem; align-items: center; justify-content: center; border-radius: 99px; min-height: 54px; min-width: 9.6rem; padding: .85rem 1.3rem; }
	.track { display: grid; gap: .14rem; font-size: .96rem; font-weight: 650; }
	.length, [role='status'] { color: var(--text-muted); font-size: .85rem; font-weight: 400; }
	.rail { height: 3px; background: var(--border); margin-top: .2rem; }
	.rail div { height: 100%; background: var(--accent); }
	.art { position: relative; filter: drop-shadow(0 22px 24px #05071659); }
	.sleeve { position: relative; display: block; width: 74%; border-radius: 3px; }
	.vinyl {
		position: absolute; width: 71%; right: 0; top: 2%; aspect-ratio: 1;
		border-radius: 50%; border: 3px solid #2b2a34;
		background: radial-gradient(circle, #13131a 1%, #dd965a 1.5% 23%, transparent 23.5%),
			repeating-radial-gradient(circle, #0000 0px 2px, #aaa5ca20 2px 3px),
			conic-gradient(from 20deg, #08090e, #414251 13%, #12131d 23%, #060608 46%, #464752 65%, #14141e 76%, #08090e);
	}
	@media (prefers-reduced-motion: no-preference) {
		.spinning { animation: spin 6s linear infinite; }
		@keyframes spin { to { transform: rotate(1turn); } }
	}
	:global(html[data-theme='high-contrast']) main { background: var(--bg); }
	:global(html[data-theme='light']) button { background: var(--accent-strong); }
	@media (max-width: 52rem) {
		.hero { grid-template-columns: 1fr; gap: 2.5rem; width: min(88%, 33rem); }
		.art { width: 86%; justify-self: center; }
		h1 { font-size: clamp(2.35rem, 10vw, 4rem); }
		.player { gap: 1rem; }
	}
</style>
