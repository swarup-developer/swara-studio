<script lang="ts">
	import { base } from '$app/paths';
</script>

<svelte:head>
	<title>Onboarding Guide — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Quick Onboarding Guide</h1>
	<p class="intro">
		Learn how to write or paste notes in Western or Indian Sargam format, switch instruments, and
		use Swara Studio efficiently with a keyboard or screen reader.
	</p>

	<section class="doc-card">
		<h2>1. Note Syntax</h2>
		<ul>
			<li><strong>Western notes:</strong> <code>C4 D4 E4 F#4 Bb3</code> (if no octave is written, octave 4 is used).</li>
			<li><strong>Indian Sargam:</strong> <code>Sa Re ga Ma Ma# Pa dha Dha ni Ni</code>. Use a leading dot <code>.Ni</code> for lower octave and trailing apostrophe <code>Sa'</code> for higher octave.</li>
			<li><strong>Chords:</strong> Wrap simultaneous notes in brackets: <code>[C4 E4 G4]:2</code></li>
			<li><strong>Durations &amp; holds:</strong> Add <code>:beats</code> after any note or chord (example: <code>Sa:1.5 Re:0.5 Pa:2</code>).</li>
			<li><strong>Rests &amp; bars:</strong> Use <code>-</code> for a rest and <code>|</code> as a visual bar separator.</li>
			<li><strong>Comments:</strong> Start a line with <code>#</code> or add <code>// note</code> inline.</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>2. Keyboard Shortcuts</h2>
		<table class="doc-table">
			<thead>
				<tr><th scope="col">Shortcut</th><th scope="col">Action</th></tr>
			</thead>
			<tbody>
				<tr><td><kbd>Space</kbd></td><td>Play / Pause / Resume (outside text inputs)</td></tr>
				<tr><td><kbd>Ctrl</kbd> + <kbd>Enter</kbd></td><td>Play / Pause from anywhere</td></tr>
				<tr><td><kbd>Escape</kbd></td><td>Stop playback</td></tr>
				<tr><td><kbd>Alt</kbd> + <kbd>↑</kbd> / <kbd>↓</kbd></td><td>Transpose +1 / −1 semitone</td></tr>
				<tr><td><kbd>Alt</kbd> + <kbd>←</kbd> / <kbd>→</kbd></td><td>Decrease / Increase BPM by 5</td></tr>
				<tr><td><kbd>Alt</kbd> + <kbd>1</kbd>–<kbd>8</kbd></td><td>Switch instrument instantly</td></tr>
				<tr><td><kbd>Tab</kbd> on Piano Keys</td><td>Navigate chromatically (C3, C#3, D3…)</td></tr>
			</tbody>
		</table>
	</section>

	<section class="doc-card">
		<h2>3. Ready to Play?</h2>
		<p>Try one of the built-in original melodies or paste your own creation in the live Studio.</p>
		<a class="btn btn-primary" href={`${base}/studio/`} style="display:inline-flex;align-items:center;text-decoration:none;">
			Open Live Studio
		</a>
	</section>
</main>

<style>
	.doc-page {
		max-width: 920px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3rem;
		display: flex;
		flex-direction: column;
		gap: 1.25rem;
	}
	h1 {
		margin: 0;
		font-size: 2rem;
	}
	.intro {
		margin: 0;
		color: var(--text-muted);
		font-size: 1.02rem;
	}
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 12px;
		padding: 1.35rem;
	}
	.doc-card h2 {
		margin: 0 0 0.75rem;
		font-size: 1.2rem;
		color: var(--accent);
	}
	.doc-card ul {
		margin: 0;
		padding-left: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}
	.doc-table {
		width: 100%;
		border-collapse: collapse;
		font-size: 0.92rem;
	}
	.doc-table th,
	.doc-table td {
		text-align: left;
		padding: 0.55rem 0.6rem;
		border-bottom: 1px solid var(--border);
	}
	kbd {
		background: var(--bg-input);
		border: 1px solid var(--border);
		border-radius: 4px;
		padding: 0.1rem 0.4rem;
		font-family: ui-monospace, monospace;
		font-size: 0.85em;
	}
</style>
