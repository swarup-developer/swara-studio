<script lang="ts">
	import { base } from '$app/paths';

	const liveTools = [
		{
			id: 'studio',
			badge: 'Flagship Tool',
			title: 'Live Music Studio',
			desc: 'Compose with Western (C4 D4 E4) or Indian Sargam (Sa Re Ga Ma) notes across Yamaha C5 Grand Piano, Rhodes, Guitar, Flute, Sitar, Strings & Drum Kit. Export MIDI and WAV.',
			href: `${base}/studio/`,
			cta: 'Open Studio'
		},
		{
			id: 'lyrics',
			badge: 'Live API',
			title: 'Lyrics Finder',
			desc: 'Search plain and time-synced (LRC) lyrics with autocomplete, line filtering, copy, and .txt / .lrc downloads via LRCLIB.',
			href: `${base}/tools/lyrics/`,
			cta: 'Open Lyrics Finder'
		},
		{
			id: 'tuner',
			badge: 'New • Mic',
			title: 'Chromatic Pitch Tuner',
			desc: 'Real-time microphone tuner showing Western notes, Indian Sargam swaras, frequency (Hz), and cents accuracy with A4 calibration.',
			href: `${base}/tools/tuner/`,
			cta: 'Open Tuner'
		},
		{
			id: 'beats',
			badge: 'New • Studio',
			title: 'Beat & Drum Pattern Maker',
			desc: '16-step percussion sequencer with Kick, Snare, Clap, Hi-Hats, Tom, preset grooves, and one-click copy into Live Studio.',
			href: `${base}/tools/beats/`,
			cta: 'Open Beat Maker'
		},
		{
			id: 'midi-extractor',
			badge: 'New • Utility',
			title: 'MIDI-to-Notes Extractor',
			desc: 'Drop any .mid file to extract clean Western and Indian Sargam notation locally — copy, download .txt, or open straight in Studio.',
			href: `${base}/tools/midi-extractor/`,
			cta: 'Open MIDI Extractor'
		}
	];

	const upcomingTools = [
		{
			title: 'Sargam ↔ Western Converter',
			desc: 'Convert full melodies between Sa Re Ga Ma and Western pitch notation for any chosen tonic Sa.'
		},
		{
			title: 'Chord & Scale Explorer',
			desc: 'Look up major, minor, 7th chords, and Indian raag scales with instant piano preview.'
		},
		{
			title: 'Tanpura / Shruti Drone',
			desc: 'Continuous acoustic Sa-Pa / Sa-Ma drone for vocal and Indian classical practice.'
		},
		{
			title: 'Audio Format & Trim Tool',
			desc: 'Trim, normalize, and convert your exported WAV clips right inside the browser.'
		}
	];
</script>

<svelte:head>
	<title>Tools — Swara Studio</title>
</svelte:head>

<main class="tools-wrap">
	<header class="tools-hero">
		<span class="eyebrow">Swara Studio Suite</span>
		<h1>Music &amp; Creator Tools</h1>
		<p class="lead">
			Everything you need to write, practice, look up lyrics, and produce music — built to be fast,
			clean, and accessible for everyone. Sign in to launch tools and save your work.
		</p>
	</header>

	<section aria-labelledby="live-tools-heading">
		<h2 id="live-tools-heading" class="section-title">Available Tools</h2>
		<div class="tool-grid">
			{#each liveTools as tool (tool.id)}
				<article class="tool-card live">
					<span class="badge">{tool.badge}</span>
					<h3>{tool.title}</h3>
					<p>{tool.desc}</p>
					<div class="card-foot">
						<a class="btn btn-primary" href={tool.href}>{tool.cta} →</a>
					</div>
				</article>
			{/each}
		</div>
	</section>

	<section aria-labelledby="roadmap-heading">
		<h2 id="roadmap-heading" class="section-title">Coming Next to Tools</h2>
		<div class="tool-grid compact">
			{#each upcomingTools as tool (tool.title)}
				<article class="tool-card upcoming">
					<span class="badge muted-badge">Planned</span>
					<h3>{tool.title}</h3>
					<p>{tool.desc}</p>
				</article>
			{/each}
		</div>
	</section>
</main>

<style>
	.tools-wrap {
		max-width: 1180px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 2.25rem;
	}
	.tools-hero {
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
		max-width: 68ch;
	}
	.eyebrow {
		font-size: 0.78rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--accent);
	}
	h1 {
		margin: 0;
		font-size: clamp(1.9rem, 3.2vw, 2.5rem);
	}
	.lead {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.section-title {
		margin: 0 0 1rem;
		font-size: 1.25rem;
	}
	.tool-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
		gap: 1.25rem;
	}
	.tool-grid.compact {
		grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
	}
	.tool-card {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.4rem;
		display: flex;
		flex-direction: column;
		gap: 0.65rem;
	}
	.tool-card.live {
		border-top: 3px solid var(--accent);
	}
	.tool-card.upcoming {
		opacity: 0.85;
	}
	.badge {
		align-self: flex-start;
		font-size: 0.72rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		padding: 0.2rem 0.6rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		color: var(--accent);
	}
	.muted-badge {
		color: var(--text-muted);
	}
	.tool-card h3 {
		margin: 0;
		font-size: 1.2rem;
	}
	.tool-card p {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.55;
		flex: 1;
	}
	.card-foot {
		padding-top: 0.5rem;
	}
</style>
