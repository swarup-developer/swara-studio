<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { base } from '$app/paths';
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

	const instruments = [
		{ name: 'Yamaha C5 Grand Piano', tag: '3-layer acoustic', desc: 'Real Salamander Grand Piano V3 recordings with warm bass and clear highs.' },
		{ name: 'Electric Piano (CP80 & Rhodes)', tag: 'Vintage keys', desc: 'Smooth stage electric piano tones for Bollywood ballads, pop, and lo-fi.' },
		{ name: 'Nylon & Steel Guitars', tag: 'Plucked strings', desc: 'Acoustic fingerstyle warmth or crisp strumming for intros and chords.' },
		{ name: 'Concert & Pan Flute', tag: 'Bansuri feel', desc: 'Breathy, expressive woodwind lines that suit classical and film melodies.' },
		{ name: 'Orchestral Strings', tag: 'Cinematic pads', desc: 'Lush ensemble chords for film scores, devotional music, and backing beds.' },
		{ name: 'Indian Sitar & Drum Kit', tag: 'Raag & rhythm', desc: 'Classical sitar recordings alongside a built-in kick, snare, hat, and tom kit.' }
	];

	const notationExamples = [
		{ label: 'Western Notes', sample: 'C4 D4 E4 G4 | [C3 G3 E4]:2', note: 'Supports sharps, flats, octaves, rests, and chords.' },
		{ label: 'Indian Sargam', sample: "Sa Re Ga Ma | Pa:2 Dha Ni Sa'", note: 'Lower/upper octave dots and apostrophes work naturally.' },
		{ label: 'Devanagari (Hindi)', sample: 'सा रे ग म | प ध नि', note: 'Paste Hindi swaras directly and hear them on piano.' },
		{ label: 'Numbered Notes', sample: "1 2 3 4 | 5 6 7 1'", note: 'Auto-converted to playable Sargam and piano keys.' }
	];

	const faqs = [
		{
			q: 'Do I need an account to use Swara Studio?',
			a: 'You can explore this home page and listen to the Yamaha C5 grand piano preview without signing in. Sign in or create a free account to open the Live Studio, Tools, Download Center, and saved projects.'
		},
		{
			q: 'Why does the piano sound more realistic now?',
			a: 'Swara Studio uses real multi-velocity Salamander Grand Piano V3 (Yamaha C5) acoustic recordings instead of synthetic oscillator beeps, with natural sustain and stereo placement.'
		},
		{
			q: 'Can I paste Bollywood or film song notes directly?',
			a: 'Yes. Paste Western notes, Sargam, Hindi Devanagari swaras, or 1–7 numbered notes in the Studio editor. Swara automatically detects the format, cleans extra labels, reads BPM hints, and converts it into playable piano notation.'
		},
		{
			q: 'Is my music private?',
			a: 'Audio playback, MIDI extraction, Pitch Tuner analysis, and WAV export run right inside your browser. Check our Privacy Policy for full details once signed in.'
		}
	];

	function stop(notice = 'Preview stopped.') {
		generation++;
		if (timer) clearInterval(timer);
		timer = undefined;
		audio.stopAll();
		progress = 0;
		playback = 'idle';
		message = notice;
	}

	async function play() {
		const request = ++generation;
		playback = 'loading';
		progress = 0;
		message = 'Loading Yamaha C5 grand piano…';
		try {
			const ctx = audio.ensureContext();
			await ctx.resume();
			if (request !== generation) return;
			await audio.selectInstrument(demo.instrument, true);
			if (request !== generation) return;
			if (!audio.hasLoaded(demo.instrument)) throw new Error('Piano recordings unavailable');
			const start = ctx.currentTime + 0.06;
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
			message = 'Playing Midnight Grand on Yamaha C5.';
			timer = setInterval(() => {
				if (request !== generation) return;
				progress = Math.max(0, Math.min(1, (ctx.currentTime - start) / duration));
				if (progress >= 1) {
					if (timer) clearInterval(timer);
					timer = undefined;
					playback = 'idle';
					message = 'Preview finished.';
				}
			}, 100);
		} catch {
			if (request !== generation) return;
			stop('');
			playback = 'error';
			message = 'Could not load the grand piano recordings. Check your connection and try again.';
		}
	}

	onMount(() => {
		const warm = setTimeout(() => {
			try {
				audio.ensureContext();
				void audio.selectInstrument(demo.instrument);
			} catch {
				// AudioContext may wait for a user gesture on strict browsers.
			}
		}, 350);
		return () => clearTimeout(warm);
	});

	onDestroy(() => {
		stop('');
		void audio.ctx?.close();
	});
</script>

<svelte:head>
	<title>Swara Studio — Hear your notes come alive</title>
</svelte:head>

<main class="home">
	<section class="hero" aria-labelledby="hero-heading">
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

		<h1 id="hero-heading">Hear your notes <em>come alive.</em></h1>
		<p class="lead">
			Compose in Western notes or Indian Sargam on a real Yamaha C5 grand piano, flute, guitar, or sitar — right in your browser.
		</p>

		<div class="hero-actions">
			<a class="btn btn-primary cta-btn" href={`${base}/studio/`}>Open Studio</a>
			<a class="btn cta-btn" href={`${base}/tools/`}>Explore Tools</a>
		</div>

		<div class="player">
			<button
				type="button"
				class="btn player-btn"
				aria-describedby="demo-title"
				onclick={() => (playback === 'playing' || playback === 'loading' ? stop() : void play())}
			>
				<svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" fill="currentColor">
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
				<span class="length">
					Yamaha C5 · {playback === 'playing' ? `${Math.floor(progress * duration)} / ` : ''}{Math.round(duration)}s
				</span>
				<div class="rail" aria-hidden="true"><div style:width={`${progress * 100}%`}></div></div>
			</div>
		</div>
		<p class="status" role="status">{message}</p>

		<ul class="trust-strip" aria-label="Highlights">
			<li><strong>90</strong> real Yamaha C5 recordings</li>
			<li><strong>4</strong> notation formats auto-detected</li>
			<li><strong>100%</strong> browser-based audio &amp; export</li>
		</ul>
	</section>

	<section class="section preview-section" aria-labelledby="preview-heading">
		<div class="section-head">
			<p class="eyebrow">Inside the studio</p>
			<h2 id="preview-heading">See your melody and hear every note</h2>
			<p class="section-lead">Write Western chords or Indian Sargam on the left, follow the visual timeline on the right, and play along on the interactive grand piano keyboard.</p>
		</div>
		<figure class="studio-figure">
			<img
				src={`${base}/images/studio-preview.jpg`}
				alt="Preview of the Swara Studio Live Studio showing the Yamaha C5 Grand Piano selector, notation editor with Sargam and chords, glowing MIDI timeline visualizer, and 2-octave piano keyboard with C3, G3, and E4 highlighted"
				width="1280"
				height="720"
				loading="lazy"
			/>
		</figure>
	</section>

	<section class="section" aria-labelledby="features-heading">
		<div class="section-head">
			<p class="eyebrow">Built for real sound</p>
			<h2 id="features-heading">Everything you need to play and finish a melody</h2>
		</div>
		<div class="feature-grid">
			<article class="card">
				<h3>Real Yamaha C5 Grand Piano</h3>
				<p>Multi-velocity acoustic Salamander Grand Piano recordings give you natural touch, warmth, and sustain — never robotic synth tones.</p>
			</article>
			<article class="card">
				<h3>Western, Sargam &amp; Paste-to-Piano</h3>
				<p>Write or paste <code>C4 D4 E4</code>, <code>Sa Re Ga Ma</code>, Hindi swaras, or numbered notes. Swara detects the format and maps it to playable keys.</p>
			</article>
			<article class="card">
				<h3>Complete Creator Toolkit</h3>
				<p>Switch seamlessly between the Studio, Pitch Tuner, 16-step Beat Maker, Lyrics Finder, MIDI Extractor, and WAV/MIDI export.</p>
			</article>
		</div>
	</section>

	<section class="section" aria-labelledby="instruments-heading">
		<div class="section-head">
			<p class="eyebrow">Sound library</p>
			<h2 id="instruments-heading">Play across acoustic and classic instruments</h2>
		</div>
		<div class="instrument-grid">
			{#each instruments as inst}
				<article class="card inst-card">
					<span class="tag">{inst.tag}</span>
					<h3>{inst.name}</h3>
					<p>{inst.desc}</p>
				</article>
			{/each}
		</div>
	</section>

	<section class="section" aria-labelledby="notation-heading">
		<div class="section-head">
			<p class="eyebrow">Smart parser</p>
			<h2 id="notation-heading">Write in the notation you already know</h2>
		</div>
		<div class="notation-grid">
			{#each notationExamples as ex}
				<article class="card notation-card">
					<h3>{ex.label}</h3>
					<pre><code>{ex.sample}</code></pre>
					<p>{ex.note}</p>
				</article>
			{/each}
		</div>
	</section>

	<section class="section" aria-labelledby="how-heading">
		<div class="section-head">
			<p class="eyebrow">How it works</p>
			<h2 id="how-heading">From idea to music in three steps</h2>
		</div>
		<div class="step-grid">
			<article class="card step-card">
				<span class="step-num">1</span>
				<h3>Write or paste your notes</h3>
				<p>Drop in a Bollywood melody, a classical alaap, or chord progressions. BPM hints are detected automatically.</p>
			</article>
			<article class="card step-card">
				<span class="step-num">2</span>
				<h3>Choose your instrument</h3>
				<p>Hear your score on Concert Grand Piano, Electric Piano, Acoustic Guitar, Flute, Orchestral Strings, or Indian Sitar.</p>
			</article>
			<article class="card step-card">
				<span class="step-num">3</span>
				<h3>Export or share</h3>
				<p>Render high-quality stereo WAV audio, download MIDI files, or share a direct link with collaborators.</p>
			</article>
		</div>
	</section>

	<section class="section" aria-labelledby="faq-heading">
		<div class="section-head">
			<p class="eyebrow">FAQ</p>
			<h2 id="faq-heading">Common questions</h2>
		</div>
		<div class="faq-list">
			{#each faqs as item}
				<details class="faq-item">
					<summary>{item.q}</summary>
					<p>{item.a}</p>
				</details>
			{/each}
		</div>
	</section>

	<section class="cta-band" aria-labelledby="start-heading">
		<div class="cta-copy">
			<h2 id="start-heading">Ready to start playing?</h2>
			<p>Sign in or create a free account to unlock the Live Studio, Tools, Download Center, and cloud projects.</p>
		</div>
		<div class="cta-actions">
			<a class="btn btn-primary cta-btn" href={`${base}/studio/`}>Open Studio</a>
			<a class="btn cta-btn" href={`${base}/login/`}>Sign In</a>
			<a class="btn cta-btn" href={`${base}/login/?mode=register`}>Create Account</a>
		</div>
	</section>
</main>

<style>
	.home {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: clamp(3rem, 7vw, 5.25rem);
		padding: clamp(2.5rem, 8vh, 5rem) 0 clamp(3rem, 6vw, 5rem);
		background: radial-gradient(ellipse at 50% 0%, color-mix(in srgb, var(--accent) 9%, transparent), transparent 55%);
	}
	.hero {
		width: min(92%, 62rem);
		margin: 0 auto;
		text-align: center;
	}
	.melody {
		width: min(17rem, 75%);
		color: var(--accent-strong);
		margin-bottom: 1.1rem;
	}
	h1 {
		margin: 0;
		font: 500 clamp(2.5rem, 6.2vw, 5rem)/1.07 Georgia, serif;
		letter-spacing: -0.04em;
		text-wrap: balance;
	}
	em {
		color: var(--accent-strong);
	}
	.lead {
		max-width: 34em;
		margin: 1.25rem auto 2rem;
		font-size: 1.12rem;
		line-height: 1.65;
		color: var(--text-muted);
		text-wrap: balance;
	}
	.hero-actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 0.75rem;
		margin-bottom: 2rem;
	}
	.cta-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		min-height: 48px;
		padding: 0.65rem 1.4rem;
		border-radius: 999px;
		text-decoration: none;
	}
	.player {
		width: fit-content;
		max-width: 100%;
		margin: 0 auto;
		padding: 0.6rem 1.35rem 0.6rem 0.6rem;
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 999px;
		box-shadow: var(--shadow);
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 1.1rem;
		flex-wrap: nowrap;
	}
	.player-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.55rem;
		min-height: 46px;
		min-width: 8.6rem;
		padding: 0.6rem 1.15rem;
		border-radius: 999px;
		border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
		flex-shrink: 0;
		white-space: nowrap;
	}
	.track {
		min-width: 12rem;
		font-variant-numeric: tabular-nums;
		display: grid;
		gap: 0.14rem;
		font-size: 0.94rem;
		font-weight: 650;
		text-align: left;
		white-space: nowrap;
	}
	.length {
		color: var(--text-muted);
		font-size: 0.82rem;
		font-weight: 400;
	}
	.rail {
		height: 4px;
		overflow: hidden;
		border-radius: 4px;
		background: var(--border);
		margin-top: 0.2rem;
	}
	.rail div {
		height: 100%;
		background: var(--accent);
	}
	.status {
		min-height: 1.4em;
		margin: 0.85rem 0 0;
		color: var(--text-muted);
		font-size: 0.86rem;
	}
	.trust-strip {
		list-style: none;
		margin: 1.75rem auto 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 0.6rem 1.75rem;
		color: var(--text-muted);
		font-size: 0.9rem;
	}
	.trust-strip strong {
		color: var(--accent-strong);
		font-variant-numeric: tabular-nums;
	}

	.section-lead {
		margin: 0.55rem 0 0;
		color: var(--text-muted);
		font-size: 0.98rem;
		line-height: 1.6;
	}
	.studio-figure {
		margin: 0;
		border-radius: 18px;
		overflow: hidden;
		border: 1px solid var(--border);
		background: var(--bg-elev);
		box-shadow: var(--shadow);
	}
	.studio-figure img {
		display: block;
		width: 100%;
		height: auto;
	}
	.section {
		width: min(92%, 70rem);
		margin: 0 auto;
	}
	.section-head {
		max-width: 42rem;
		margin-bottom: 1.5rem;
	}
	.eyebrow {
		margin: 0 0 0.4rem;
		font-size: 0.76rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.09em;
		color: var(--accent);
	}
	h2 {
		margin: 0;
		font: 500 clamp(1.65rem, 3.2vw, 2.35rem)/1.18 Georgia, serif;
		letter-spacing: -0.02em;
	}
	h3 {
		margin: 0;
		font-size: 1.06rem;
		font-weight: 650;
	}
	.feature-grid,
	.step-grid,
	.instrument-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
		gap: 1.1rem;
	}
	.notation-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
		gap: 1.1rem;
	}
	.card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.4rem;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
	}
	.card p {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.6;
		font-size: 0.94rem;
	}
	.tag {
		align-self: flex-start;
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--secondary);
	}
	.notation-card pre {
		margin: 0.15rem 0;
		padding: 0.7rem 0.85rem;
		background: var(--bg-input);
		border: 1px solid var(--border);
		border-radius: 10px;
		overflow-x: auto;
	}
	.notation-card code {
		background: transparent;
		border: 0;
		padding: 0;
		font-size: 0.9rem;
		color: var(--accent-strong);
		white-space: pre-wrap;
		word-break: break-word;
	}
	.step-num {
		width: 1.9rem;
		height: 1.9rem;
		display: grid;
		place-items: center;
		border-radius: 50%;
		background: color-mix(in srgb, var(--accent) 18%, transparent);
		color: var(--accent-strong);
		border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
		font-size: 0.88rem;
		font-weight: 750;
	}

	.faq-list {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		width: 100%;
	}
	.faq-item {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 0.95rem 1.25rem;
	}
	.faq-item summary {
		cursor: pointer;
		font-weight: 650;
		font-size: 1rem;
		list-style-position: outside;
	}
	.faq-item[open] summary {
		color: var(--accent-strong);
	}
	.faq-item p {
		margin: 0.65rem 0 0;
		color: var(--text-muted);
		line-height: 1.6;
		font-size: 0.94rem;
	}

	.cta-band {
		width: min(92%, 70rem);
		margin: 0 auto;
		padding: clamp(1.6rem, 4vw, 2.5rem);
		border-radius: 20px;
		background: var(--bg-elev);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1.5rem;
		flex-wrap: wrap;
	}
	.cta-copy {
		max-width: 34rem;
	}
	.cta-copy h2 {
		font-size: clamp(1.4rem, 2.6vw, 1.85rem);
	}
	.cta-copy p {
		margin: 0.45rem 0 0;
		color: var(--text-muted);
		font-size: 0.96rem;
		line-height: 1.55;
	}
	.cta-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.65rem;
	}

	:global(html[data-theme='high-contrast']) .home {
		background: var(--bg);
	}
	@media (max-width: 34rem) {
		.player {
			border-radius: 1.4rem;
			padding: 0.95rem;
			flex-direction: column;
			flex-wrap: wrap;
			gap: 0.7rem;
		}
		.track {
			min-width: 0;
			text-align: center;
		}
	}
</style>
