<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import { StudioAudioEngine, INSTRUMENT_CATALOG } from '$lib/audio';
	import { parseScore, clampMidi, midiToWestern, DEMO_PRESETS } from '$lib/parser';

	const audio = new StudioAudioEngine();

	let greeting = $state('Welcome to Swara Studio');
	let quickNotes = $state('Sa:1.5 Re:0.5 Ga:1 Ma:1 | Pa:2 Dha:1 Pa:1 | Ma:1 Ga:1 Re:1 Sa:2');
	let quickInstrument = $state('splendid-grand');
	let quickBpm = $state(100);
	let playing = $state(false);
	let loading = $state(false);
	let playbackGeneration = 0;
	let statusText = $state('Ready — paste notes above and click Process & Play.');
	let activeTimeoutIds: ReturnType<typeof setTimeout>[] = [];
	let latestPost = $state<{ slug: string; tag: string; title: string; excerpt: string; published_at: string } | null>(null);

	const TIPS = [
		'Use holds like Sa:2 or C4:2.5 to let piano chords ring smoothly before moving to the next measure.',
		'Switch the tonic Sa note in Full Studio to transpose any Indian Sargam melody instantly into a new scale.',
		'Save the Salamander Grand Piano V3 bank in the Download Center for faster offline playback inside your browser.',
		'Add chords with square brackets like [C4 E4 G4]:2 — Swara Studio adds subtle human timing for realistic strumming.',
		'Use // comments inside your score to label sections like // Intro or // Chorus without affecting playback.'
	];
	const tipOfTheDay = $derived.by(() => {
		const now = new Date();
		const dayOfYear = Math.floor((now.getTime() - new Date(now.getFullYear(), 0, 0).getTime()) / 86400000);
		return TIPS[Math.abs(dayOfYear) % TIPS.length];
	});

	const parsed = $derived(parseScore(quickNotes, 4, 60));

	const studioLink = $derived.by(() => {
		if (typeof btoa === 'undefined') return `${base}/studio/`;
		try {
			const payload = btoa(
				unescape(
					encodeURIComponent(
						JSON.stringify({ n: quickNotes, b: quickBpm, i: quickInstrument, t: 0, r: 60 })
					)
				)
			);
			return `${base}/studio/#score=${payload}`;
		} catch {
			return `${base}/studio/`;
		}
	});

	function clearTimers() {
		for (const id of activeTimeoutIds) clearTimeout(id);
		activeTimeoutIds = [];
	}

	function stopPreview() {
		playbackGeneration++;
		loading = false;
		playing = false;
		clearTimers();
		audio.stopAll();
		statusText = 'Stopped.';
	}

	async function processAndPlay() {
		if (parsed.events.length === 0) {
			statusText = 'No playable notes detected. Try typing C4 D4 E4 or Sa Re Ga Ma.';
			return;
		}
		stopPreview();
		const generation = playbackGeneration;
		const score = parsed;
		const instrument = quickInstrument;
		const bpm = quickBpm;
		loading = true;
		statusText = `Loading ${INSTRUMENT_CATALOG[quickInstrument].label}…`;
		const ctx = audio.ensureContext();
		await audio.selectInstrument(instrument, true);
		if (generation !== playbackGeneration) return;
		loading = false;
		if (!audio.hasLoaded(instrument)) { statusText = "Recorded instrument unavailable. Check your connection and retry."; return; }
		await ctx.resume();
		if (generation !== playbackGeneration) return;
		playing = true;

		const secPerBeat = 60 / bpm;
		const startAt = ctx.currentTime + 0.08;
		statusText = `Playing ${score.events.length} processed notes (${score.totalBeats.toFixed(1)} beats) on ${INSTRUMENT_CATALOG[instrument].label}.`;

		for (const ev of score.events) {
			const when = startAt + ev.startBeat * secPerBeat;
			const dur = Math.max(0.2, ev.durationBeats * secPerBeat);
			ev.midi.forEach((m, i) => {
				audio.playNote(clampMidi(m), {
					time: Math.max(startAt, when + i * 0.009 + (Math.random() - 0.5) * 0.012),
					duration: dur,
					velocity: Math.max(0.28, Math.min(1, ev.velocity + (i === 0 ? 0.015 : -0.05) + (Math.random() - 0.5) * 0.09))
				});
			});
		}

		const endMs = Math.ceil((score.totalBeats * secPerBeat + 0.4) * 1000);
		activeTimeoutIds.push(
			setTimeout(() => {
				playing = false;
				statusText = `Finished playing ${score.events.length} notes. Open Full Studio to tweak reverb, transpose, or export MIDI.`;
			}, endMs)
		);
	}

	function loadSample(key: keyof typeof DEMO_PRESETS) {
		const p = DEMO_PRESETS[key];
		stopPreview();
		quickNotes = p.notes;
		quickBpm = p.bpm;
		quickInstrument = p.instrument;
		statusText = `Loaded sample melody (${key.replace('-', ' ')}). Click Process & Play to listen.`;
	}

	onMount(() => {
		const hour = new Date().getHours();
		if (hour < 12) greeting = 'Good morning — welcome to Swara Studio';
		else if (hour < 17) greeting = 'Good afternoon — welcome to Swara Studio';
		else greeting = 'Good evening — welcome to Swara Studio';

		fetch(`${base}/api/blog`, { cache: 'no-store' })
			.then((r) => (r.ok ? r.json() : []))
			.then((posts: typeof latestPost[]) => {
				if (Array.isArray(posts) && posts.length > 0) {
					latestPost = posts.find((p) => (p as { featured?: boolean } | null)?.featured) ?? posts[0];
				}
			})
			.catch(() => {});

		return () => {
			playbackGeneration++;
			clearTimers();
			audio.stopAll();
			void audio.ctx?.close();
		};
	});
</script>

<svelte:head>
	<title>Swara Studio — Turn Written Notes Into Lifelike Music</title>
</svelte:head>

<main class="landing">
	<section class="hero" aria-labelledby="hero-title">
		<div class="hero-copy">
			<span class="greeting-pill">{greeting}</span>
			<h1 id="hero-title">Write notes. Hear real acoustic music instantly.</h1>
			<p class="lead">
				Whether it’s a classical raag, a film melody, or your own original composition, paste your
				notes in <strong>Western</strong> or <strong>Indian Sargam</strong> format and play them on
				studio-recorded Grand Piano, Acoustic Guitar, or Flute—accessible for every listener.
			</p>
			<div class="hero-actions">
				<a class="btn btn-primary cta" href={`${base}/studio/`}>Open Full Studio</a>
				<a class="btn btn-secondary cta" href={`${base}/onboarding/`}>Quick Guide</a>
			</div>
			<div class="instrument-pills" aria-label="Available instruments">
				<span>Concert Grand</span>
				<span>Electric Piano</span>
				<span>Nylon Guitar</span>
				<span>Steel Guitar</span>
				<span>Concert Flute</span>
				<span>Pan Flute</span>
				<span>Strings</span>
			</div>
		</div>

		<!-- Instant Process & Play Card right on the Home Page -->
		<aside class="quick-player" aria-labelledby="quick-heading">
			<div class="qp-header">
				<div>
					<h2 id="quick-heading">Instant Process &amp; Play</h2>
					<p>Test any melody right here before opening the full studio.</p>
				</div>
				<div class="qp-presets">
					<button type="button" class="btn btn-tiny" onclick={() => loadSample('morning-raag')}>Sargam</button>
					<button type="button" class="btn btn-tiny" onclick={() => loadSample('midnight-grand')}>Piano</button>
					<button type="button" class="btn btn-tiny" onclick={() => loadSample('acoustic-breeze')}>Guitar</button>
					<button type="button" class="btn btn-tiny" onclick={() => loadSample('bansuri-calm')}>Flute</button>
					<button type="button" class="btn btn-tiny" onclick={() => loadSample('sitar-alaap')}>Sitar</button>
				</div>
			</div>

			<label for="quick-notes" class="sr-only">Paste notes to process and play</label>
			<textarea id="quick-notes" rows="4" spellcheck="false" bind:value={quickNotes}></textarea>

			<div class="qp-controls">
				<label class="qp-field">
					<span>Instrument</span>
					<select bind:value={quickInstrument} disabled={loading || playing}>
						{#each Object.entries(INSTRUMENT_CATALOG) as [id, meta] (id)}
							<option value={id}>{meta.label}</option>
						{/each}
					</select>
				</label>
				<label class="qp-field bpm-field">
					<span>BPM: {quickBpm}</span>
					<input type="range" min="45" max="200" bind:value={quickBpm} />
				</label>
			</div>

			<div class="qp-preview" aria-live="polite">
				<strong>{parsed.events.length}</strong> notes processed ({parsed.totalBeats.toFixed(1)} beats)
				{#if parsed.events.length > 0}
					• First pitches:
					<code>{parsed.events.slice(0, 5).map((e) => e.midi.map(midiToWestern).join('+')).join(' ')}</code>
				{/if}
			</div>

			<div class="qp-actions">
				<button type="button" class="btn btn-primary" disabled={loading} onclick={() => void processAndPlay().catch(() => { stopPreview(); statusText = 'Could not start playback. Please retry.'; })}>
					{loading ? 'Loading recordings...' : playing ? 'Replay' : 'Process & Play'}
				</button>
				{#if playing || loading}
					<button type="button" class="btn" onclick={stopPreview}>Stop</button>
				{/if}
				<a class="btn btn-secondary studio-link" href={studioLink}>Open in Full Studio →</a>
			</div>

			<p class="qp-status" role="status">{statusText}</p>
		</aside>
	</section>

	<section class="pulse-grid" aria-label="Tip of the day and latest announcement">
		<article class="pulse-card tip-card">
			<span class="pulse-badge">Tip of the Day</span>
			<h2>Practice &amp; Studio Tip</h2>
			<p>{tipOfTheDay}</p>
			<a class="pulse-link" href={`${base}/onboarding/`}>Explore Quick Guide →</a>
		</article>

		<article class="pulse-card announcement-card">
			<span class="pulse-badge">{latestPost?.tag ?? 'Announcement'}</span>
			{#if latestPost}
				<h2>{latestPost.title}</h2>
				<p>{latestPost.excerpt}</p>
				<a class="pulse-link" href={`${base}/blog/post/?slug=${encodeURIComponent(latestPost.slug)}`}>Read Announcement →</a>
			{:else}
				<h2>Download Center &amp; Offline Audio</h2>
				<p>Download open-source Yamaha C5 Grand Piano and Sitar recordings into browser storage and manage cache anytime in Settings.</p>
				<a class="pulse-link" href={`${base}/downloads/`}>Open Download Center →</a>
			{/if}
		</article>
	</section>

	<section class="highlights" aria-labelledby="highlights-title">
		<div class="section-head">
			<h2 id="highlights-title">Built to Feel Like a Real Instrument</h2>
			<p>Warm, natural sound and thoughtful accessibility working together seamlessly.</p>
		</div>
		<div class="grid">
			<article class="card">
				<h3>Studio-Grade Audio</h3>
				<p>
					Real multi-velocity recordings routed through warm instrument tone shaping, smooth
					concert-hall reverb, stereo panning, and gentle dynamics control to reduce clipping.
				</p>
			</article>
			<article class="card">
				<h3>Welcoming &amp; Accessible</h3>
				<p>
					Designed for blind, low-vision, and sighted musicians alike—with chromatic keyboard tab
					order, clear screen-reader alerts, High Contrast mode, and scalable typography.
				</p>
			</article>
			<article class="card">
				<h3>Western, Sargam &amp; MIDI</h3>
				<p>
					Understand <code>C4 D4 E4</code>, <code>Sa Re Ga Ma</code> with selectable tonic
					<code>Sa</code>, full chords, rests, and drag-and-drop <code>.mid</code> import/export.
				</p>
			</article>
			<article class="card">
				<h3>Offline Download Center</h3>
				<p>
					Download open-source Yamaha C5 Grand Piano and Sitar packs directly into your browser
					storage for fast playback, and clear cached audio anytime inside Settings.
				</p>
				<a class="card-link" href={`${base}/downloads/`}>Browse Downloads →</a>
			</article>
		</div>
	</section>

	<section class="callout" aria-labelledby="ready-title">
		<h2 id="ready-title">Make your first melody today</h2>
		<p>Open the full studio for the interactive 3-octave keyboard, falling-notes view, metronome, and MIDI tools.</p>
		<div class="hero-actions center">
			<a class="btn btn-primary cta" href={`${base}/studio/`}>Launch Live Studio</a>
			<a class="btn btn-ghost cta" href={`${base}/accessibility/`}>Our Accessibility Commitment</a>
		</div>
	</section>
</main>

<style>
	.landing {
		max-width: 1320px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 2.75rem;
	}
	.pulse-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
		gap: 1.1rem;
	}
	.pulse-card {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.25rem 1.4rem;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
	}
	.tip-card {
		border-left: 4px solid var(--accent);
	}
	.announcement-card {
		border-left: 4px solid var(--secondary);
	}
	.pulse-badge {
		align-self: flex-start;
		font-size: 0.72rem;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		font-weight: 700;
		padding: 0.2rem 0.6rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		color: var(--accent);
	}
	.announcement-card .pulse-badge {
		color: var(--secondary);
	}
	.pulse-card h2 {
		margin: 0;
		font-size: 1.15rem;
	}
	.pulse-card p {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.55;
		flex: 1;
	}
	.pulse-link,
	.card-link {
		color: var(--accent);
		font-weight: 600;
		text-decoration: none;
		margin-top: 0.25rem;
	}
	.pulse-link:hover,
	.card-link:hover {
		text-decoration: underline;
	}
	.hero {
		display: grid;
		grid-template-columns: minmax(0, 1.05fr) minmax(320px, 0.95fr);
		gap: 2rem;
		align-items: center;
		padding: 2.25rem;
		border-radius: 20px;
		border: 1px solid var(--border);
		background:
			radial-gradient(circle at 12% 18%, rgba(242, 183, 73, 0.14), transparent 46%),
			radial-gradient(circle at 88% 82%, rgba(79, 209, 197, 0.12), transparent 48%),
			var(--bg-elev);
		box-shadow: var(--shadow);
	}
	@media (max-width: 980px) {
		.hero {
			grid-template-columns: 1fr;
			padding: 1.5rem;
		}
	}
	.greeting-pill {
		display: inline-flex;
		align-items: center;
		padding: 0.35rem 0.85rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--accent);
		color: var(--accent);
		font-size: 0.82rem;
		font-weight: 700;
		margin-bottom: 1rem;
	}
	h1 {
		margin: 0 0 1rem;
		font-size: clamp(2rem, 4vw, 3.05rem);
		line-height: 1.12;
		letter-spacing: -0.02em;
	}
	.lead {
		margin: 0 0 1.5rem;
		font-size: 1.06rem;
		color: var(--text-muted);
		max-width: 56ch;
	}
	.hero-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}
	.hero-actions.center {
		justify-content: center;
	}
	.cta {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
		padding: 0.68rem 1.35rem;
		font-size: 1rem;
		border-radius: 10px;
	}
	.instrument-pills {
		margin-top: 1.5rem;
		display: flex;
		flex-wrap: wrap;
		gap: 0.45rem;
	}
	.instrument-pills span {
		font-size: 0.76rem;
		font-weight: 600;
		padding: 0.25rem 0.65rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		color: var(--text-muted);
	}
	/* Quick Player Card */
	.quick-player {
		background: var(--bg);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
	}
	.qp-header {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0.5rem;
		align-items: flex-start;
	}
	.qp-header h2 {
		margin: 0;
		font-size: 1.1rem;
	}
	.qp-header p {
		margin: 0.15rem 0 0;
		font-size: 0.82rem;
		color: var(--text-muted);
	}
	.qp-presets {
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem;
	}
	.qp-controls {
		display: grid;
		grid-template-columns: 1.4fr 1fr;
		gap: 0.75rem;
		align-items: end;
	}
	@media (max-width: 520px) {
		.qp-controls {
			grid-template-columns: 1fr;
		}
	}
	.qp-field {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		font-size: 0.82rem;
		color: var(--text-muted);
	}
	.bpm-field input[type='range'] {
		width: 100%;
		min-height: 38px;
		accent-color: var(--accent);
	}
	.qp-preview {
		font-size: 0.82rem;
		color: var(--secondary);
		font-weight: 600;
	}
	.qp-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.studio-link {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
	}
	.qp-status {
		margin: 0;
		font-size: 0.78rem;
		color: var(--text-muted);
	}
	/* Highlights */
	.section-head {
		text-align: center;
		margin-bottom: 1.5rem;
	}
	.section-head h2 {
		margin: 0 0 0.4rem;
		font-size: 1.65rem;
	}
	.section-head p {
		margin: 0;
		color: var(--text-muted);
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(245px, 1fr));
		gap: 1rem;
	}
	.card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1.35rem;
	}
	.card h3 {
		margin: 0 0 0.5rem;
		font-size: 1.05rem;
		color: var(--accent);
	}
	.card p {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.92rem;
	}
	.callout {
		background: var(--bg-elev);
		border: 1px solid var(--accent);
		border-radius: 16px;
		padding: 2.25rem 1.5rem;
		text-align: center;
	}
	.callout h2 {
		margin: 0 0 0.5rem;
		font-size: 1.5rem;
	}
	.callout p {
		margin: 0 0 1.25rem;
		color: var(--text-muted);
	}
</style>
