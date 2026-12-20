<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { base } from '$app/paths';
	import { INSTRUMENT_CATALOG, StudioAudioEngine } from '$lib/audio';
	import { DEMO_PRESETS, parseScore } from '$lib/parser';

	type DemoEntry = {
		id: string;
		title: string;
		desc: string;
		instrument: string;
		instrumentLabel: string;
		bpm: number;
		seconds: number;
		events: ReturnType<typeof parseScore>['events'];
	};

	const DEMO_META: Record<string, { title: string; desc: string }> = {
		'midnight-grand': { title: 'Midnight Grand', desc: 'Warm piano chords and a singing melody.' },
		'morning-raag': { title: 'Morning Raag', desc: 'Indian Sargam notes on a concert piano.' },
		'bollywood-masti': { title: 'Bollywood Masti', desc: 'Upbeat film-style Sargam piano groove.' },
		'hollywood-theme': { title: 'Cinematic Theme', desc: 'Big screen piano melody with full chords.' },
		'acoustic-breeze': { title: 'Acoustic Breeze', desc: 'Gentle nylon guitar arpeggio.' },
		'bansuri-calm': { title: 'Evening Flute', desc: 'Soft bansuri-style flute lines.' }
	};
	const DEMO_ORDER = ['midnight-grand', 'morning-raag', 'bollywood-masti', 'hollywood-theme', 'acoustic-breeze', 'bansuri-calm'];
	const demoEntries: DemoEntry[] = DEMO_ORDER.filter(id => id in DEMO_PRESETS).map(id => {
		const preset = DEMO_PRESETS[id];
		const score = parseScore(preset.notes);
		return {
			id,
			...DEMO_META[id],
			instrument: preset.instrument,
			instrumentLabel: INSTRUMENT_CATALOG[preset.instrument]?.label ?? 'Piano',
			bpm: preset.bpm,
			seconds: Math.round(score.totalBeats * (60 / preset.bpm) + 1),
			events: score.events
		};
	});
	const heroDemo = demoEntries[0];

	const pageLinks = [
		{ href: `${base}/studio/`, title: 'Live Music Studio', desc: 'Compose and play piano, guitar, flute, sitar and drums.' },
		{ href: `${base}/tools/`, title: 'Tools', desc: 'All music and creator tools in one place.' },
		{ href: `${base}/tools/lyrics/`, title: 'Lyrics Finder', desc: 'Find plain and time-synced lyrics.' },
		{ href: `${base}/tools/tuner/`, title: 'Pitch Tuner', desc: 'Tune with your microphone and Sargam swaras.' },
		{ href: `${base}/tools/beats/`, title: 'Beat Maker', desc: 'Build 16-step drum patterns.' },
		{ href: `${base}/tools/midi-extractor/`, title: 'MIDI Extractor', desc: 'Turn MIDI files into clean notes.' },
		{ href: `${base}/downloads/`, title: 'Download Center', desc: 'Save piano and sitar recordings for offline use.' },
		{ href: `${base}/settings/`, title: 'Settings', desc: 'Change theme, text size, cache and account.' },
		{ href: `${base}/profile/`, title: 'My Profile', desc: 'Manage your account and cloud projects.' },
		{ href: `${base}/login/`, title: 'Sign In', desc: 'Open your saved work and cloud projects.' },
		{ href: `${base}/login/?mode=register`, title: 'Create Account', desc: 'Make a free Swara Studio account.' },
		{ href: `${base}/blog/`, title: 'Blog & Updates', desc: 'News and release notes.' },
		{ href: `${base}/help/`, title: 'Help Center', desc: 'Guides and answers to common questions.' },
		{ href: `${base}/onboarding/`, title: 'Quick Guide', desc: 'Learn Swara Studio in a few steps.' },
		{ href: `${base}/accessibility/`, title: 'Accessibility', desc: 'How the site supports every user.' },
		{ href: `${base}/contact/`, title: 'Contact Us', desc: 'Send feedback or questions.' },
		{ href: `${base}/privacy/`, title: 'Privacy Policy', desc: 'How we handle your data.' },
		{ href: `${base}/terms/`, title: 'Terms & DMCA', desc: 'Rules for using Swara Studio.' }
	];

	const audio = new StudioAudioEngine();
	let activeId = $state<string | null>(null);
	let playback = $state<'idle' | 'playing'>('idle');
	let progress = $state(0);
	let message = $state('');
	let generation = 0;
	let timer: ReturnType<typeof setInterval> | undefined;
	let startedAt = 0;

	function stopClock() {
		if (timer) clearInterval(timer);
		timer = undefined;
	}

	function stopDemo(notice = 'Demo stopped.') {
		generation++;
		stopClock();
		audio.stopAll();
		playback = 'idle';
		activeId = null;
		progress = 0;
		if (notice) message = notice;
	}

	function playDemo(id: string) {
		const entry = demoEntries.find(item => item.id === id);
		if (!entry) return;
		if (playback === 'playing' && activeId === id) {
			stopDemo();
			return;
		}
		const request = ++generation;
		stopClock();
		audio.stopAll();
		const ctx = audio.ensureContext();
		void ctx.resume();
		// Start at once. Recorded samples load in the background and replace the built-in piano tone when ready.
		void audio.selectInstrument(entry.instrument);
		activeId = id;
		playback = 'playing';
		progress = 0;
		const secondsPerBeat = 60 / entry.bpm;
		const start = ctx.currentTime + 0.05;
		startedAt = start;
		for (const event of entry.events) {
			for (const note of event.midi) {
				audio.playNote(note, {
					time: start + event.startBeat * secondsPerBeat,
					duration: event.durationBeats * secondsPerBeat,
					velocity: event.velocity
				});
			}
		}
		message = `Now playing ${entry.title}.`;
		timer = setInterval(() => {
			if (request !== generation || !audio.ctx) return;
			progress = Math.max(0, Math.min(1, (audio.ctx.currentTime - startedAt) / entry.seconds));
			if (progress >= 1) {
				stopClock();
				playback = 'idle';
				activeId = null;
				message = `${entry.title} finished.`;
			}
		}, 100);
	}

	onMount(() => {
		// Warm the piano recordings so the first click usually plays real samples with zero wait.
		const warm = setTimeout(() => {
			audio.ensureContext();
			void audio.selectInstrument(heroDemo.instrument);
		}, 250);
		return () => clearTimeout(warm);
	});

	onDestroy(() => {
		generation++;
		stopClock();
		audio.stopAll();
		void audio.ctx?.close();
	});
</script>

<svelte:head>
	<title>Swara Studio — Hear your notes come alive</title>
</svelte:head>

<main class="home">
	<aside class="announcement" aria-label="Announcement">
		<span class="announcement-tag">Announcement</span>
		<p>New: paste notes from any song in Studio — Swara detects the notes and plays them on piano.</p>
		<a href={`${base}/studio/`}>Try it now →</a>
	</aside>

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
		<p class="greeting">Namaste, welcome to Swara Studio</p>
		<h1 id="hero-heading">Hear your notes <em>come alive.</em></h1>
		<p class="lead">Write in Western notes or Indian Sargam. Play your melody on piano, flute or sitar in your browser. Paste any song notes and Swara turns them into piano music.</p>
		<div class="player">
			<button
				type="button"
				class="btn btn-primary"
				aria-describedby="demo-title"
				onclick={() => playDemo(heroDemo.id)}
			>
				<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" fill="currentColor">
					{#if playback === 'playing' && activeId === heroDemo.id}
						<rect x="4" y="4" width="16" height="16" rx="2" />
					{:else}
						<path d="M5 3 Q5 1 7 2 L22 11 Q23 12 22 13 L7 22 Q5 23 5 21Z" />
					{/if}
				</svg>
				{playback === 'playing' && activeId === heroDemo.id ? 'Stop demo' : 'Play demo'}
			</button>
			<div class="track">
				<span id="demo-title">{heroDemo.title}</span>
				<span class="length">Piano · {#if playback === 'playing' && activeId === heroDemo.id}{Math.floor(progress * heroDemo.seconds)} / {/if}{heroDemo.seconds} seconds</span>
				<div class="rail" aria-hidden="true"><div style:width={`${(activeId === heroDemo.id ? progress : 0) * 100}%`}></div></div>
			</div>
		</div>
		<p class="status" role="status">{message}</p>
		<div class="hero-links">
			<a class="btn btn-primary" href={`${base}/studio/`}>Open Studio</a>
			<a class="btn" href={`${base}/tools/`}>Explore Tools</a>
		</div>
	</section>

	<section class="section" aria-labelledby="demos-heading">
		<div class="section-head">
			<p class="eyebrow">Instant demos</p>
			<h2 id="demos-heading">What kind of music you can create</h2>
			<p class="lead">Press play on any demo. Each one starts at once — no processing screen, no waiting.</p>
		</div>
		<div class="demo-grid">
			{#each demoEntries as demo (demo.id)}
				<article class="demo-card" class:active={activeId === demo.id}>
					<h3>{demo.title}</h3>
					<p>{demo.desc}</p>
					<span class="meta">{demo.instrumentLabel} · {demo.bpm} BPM · {demo.seconds}s</span>
					<div class="card-foot">
						<button type="button" class="btn" onclick={() => playDemo(demo.id)}>
							{playback === 'playing' && activeId === demo.id ? 'Stop' : 'Play'}
							<span class="sr-only"> {demo.title} demo</span>
						</button>
						<a class="card-link" href={`${base}/studio/`}>Edit in Studio →</a>
					</div>
				</article>
			{/each}
		</div>
	</section>

	<section class="section" aria-labelledby="how-heading">
		<div class="section-head">
			<p class="eyebrow">How it works</p>
			<h2 id="how-heading">Write. Paste. Play.</h2>
		</div>
		<div class="step-grid">
			<article class="step-card">
				<span class="step-num">1</span>
				<h3>Write or paste any notes</h3>
				<p>Type Western notes like C4 D4 E4, Sargam like Sa Re Ga Ma, Hindi swaras, or numbers 1 2 3. Swara detects the format for you.</p>
				<a class="card-link" href={`${base}/studio/`}>Open Note Editor →</a>
			</article>
			<article class="step-card">
				<span class="step-num">2</span>
				<h3>Swara converts it to piano</h3>
				<p>Pasted song notes are cleaned and converted to playable piano notation. Swara also reads the BPM when it is in the text.</p>
				<a class="card-link" href={`${base}/studio/`}>Try paste to piano →</a>
			</article>
			<article class="step-card">
				<span class="step-num">3</span>
				<h3>Listen and share</h3>
				<p>Play your song at once, switch instruments, and export MIDI, WAV or a share link. Save projects to your account.</p>
				<a class="card-link" href={`${base}/tools/midi-extractor/`}>Open MIDI Extractor →</a>
			</article>
		</div>
	</section>

	<section class="section" aria-labelledby="pages-heading">
		<div class="section-head">
			<p class="eyebrow">Site map</p>
			<h2 id="pages-heading">Explore every page</h2>
			<p class="lead">Jump straight to any part of Swara Studio.</p>
		</div>
		<div class="page-grid">
			{#each pageLinks as link (link.href)}
				<a class="page-card" href={link.href}>
					<strong>{link.title}</strong>
					<span>{link.desc}</span>
				</a>
			{/each}
		</div>
	</section>
</main>

<style>
	.home {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: clamp(2.5rem, 6vw, 4.5rem);
		padding-bottom: clamp(2rem, 6vw, 4rem);
		background: radial-gradient(ellipse at 50% 12%, color-mix(in srgb, var(--accent) 6%, transparent), transparent 58%);
	}
	.announcement {
		width: min(94%, 68rem);
		margin: 1rem auto 0;
		padding: 0.6rem 1rem;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: center;
		gap: 0.65rem;
		text-align: center;
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 999px;
		font-size: 0.9rem;
	}
	.announcement p { margin: 0; color: var(--text-muted); }
	.announcement a { color: var(--accent); font-weight: 700; text-decoration: none; white-space: nowrap; }
	.announcement a:hover { text-decoration: underline; }
	.announcement-tag {
		font-size: 0.7rem;
		font-weight: 800;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		padding: 0.2rem 0.6rem;
		border-radius: 999px;
		background: var(--accent);
		color: var(--accent-ink);
	}
	.hero {
		width: min(92%, 68rem);
		margin: 0 auto;
		text-align: center;
	}
	.greeting {
		margin: 0 0 0.6rem;
		font-size: 0.9rem;
		font-weight: 700;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--accent);
	}
	.melody { width: min(19rem, 80%); color: var(--accent-strong); margin-bottom: 0.75rem; }
	h1 { margin: 0; font: 500 clamp(2.5rem, 6.6vw, 5.5rem)/1.08 Georgia, serif; letter-spacing: -.045em; text-wrap: balance; }
	em { color: var(--accent-strong); }
	.lead { max-width: 34em; margin: 1.2rem auto 1.8rem; font-size: 1.08rem; line-height: 1.65; color: var(--text-muted); text-wrap: balance; }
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
	.status { min-height: 1.5em; margin: 1rem 0 0; color: var(--text-muted); font-size: .85rem; }
	.player button { display: inline-flex; gap: .65rem; align-items: center; justify-content: center; border-radius: 99px; min-height: 54px; min-width: 9.6rem; padding: .85rem 1.3rem; }
	.track { min-width: min(10rem, 100%); font-variant-numeric: tabular-nums; display: grid; gap: .14rem; font-size: .96rem; font-weight: 650; text-align: left; }
	.length { color: var(--text-muted); font-size: .85rem; font-weight: 400; }
	.rail { height: 5px; overflow: hidden; border-radius: 5px; background: var(--border); margin-top: .2rem; }
	.rail div { height: 100%; background: var(--accent); }
	.hero-links { margin-top: 1.2rem; display: flex; flex-wrap: wrap; gap: 0.75rem; justify-content: center; }
	.hero-links .btn { display: inline-flex; align-items: center; text-decoration: none; }
	.section { width: min(92%, 72rem); margin: 0 auto; }
	.section-head { max-width: 44rem; margin-bottom: 1.4rem; }
	.eyebrow { margin: 0 0 0.35rem; font-size: 0.78rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: var(--accent); }
	h2 { margin: 0; font: 600 clamp(1.7rem, 3.4vw, 2.4rem)/1.15 Georgia, serif; letter-spacing: -0.02em; }
	.section-head .lead { margin: 0.7rem 0 0; font-size: 1rem; }
	h3 { margin: 0; font-size: 1.12rem; }
	.demo-grid, .step-grid, .page-grid { display: grid; gap: 1rem; }
	.demo-grid { grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); }
	.step-grid { grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); }
	.page-grid { grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); }
	.demo-card, .step-card, .page-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
	}
	.demo-card.active { border-color: var(--accent); box-shadow: var(--shadow); }
	.demo-card p, .step-card p { margin: 0; color: var(--text-muted); line-height: 1.55; font-size: 0.95rem; }
	.card-foot { margin-top: auto; padding-top: 0.5rem; display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; }
	.card-link { color: var(--accent); font-weight: 700; font-size: 0.86rem; text-decoration: none; }
	.card-link:hover { text-decoration: underline; }
	.meta { color: var(--text-muted); font-size: 0.78rem; }
	.step-num {
		width: 2rem;
		height: 2rem;
		display: grid;
		place-items: center;
		border-radius: 50%;
		background: var(--accent);
		color: var(--accent-ink);
		font-weight: 800;
	}
	.page-card {
		text-decoration: none;
		color: var(--text);
		transition: border-color 0.12s ease, transform 0.08s ease;
	}
	.page-card:hover, .page-card:focus-visible { border-color: var(--accent); transform: translateY(-1px); }
	.page-card strong { font-size: 1rem; }
	.page-card span { color: var(--text-muted); font-size: 0.86rem; line-height: 1.45; }
	:global(html[data-theme='high-contrast']) .home { background: var(--bg); }
	:global(html[data-theme='light']) .hero .btn-primary { background: var(--accent-strong); }
	@media (max-width: 28rem) {
		.announcement { border-radius: 16px; }
		.player { border-radius: 1.5rem; padding: 1rem; flex-direction: column; gap: .75rem; }
		.track { text-align: center; }
	}
</style>
