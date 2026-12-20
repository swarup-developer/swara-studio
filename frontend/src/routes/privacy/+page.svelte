<svelte:head>
	<title>Privacy Policy — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Privacy Policy</h1>
	<p class="intro">Last updated: December 2026</p>

	<section class="doc-card">
		<h2>1. Local-First by Default</h2>
		<p>
			Notes you paste, edit, play, import (<code>.mid</code>), or save are processed directly in your
			browser. When you click <strong>Save Locally</strong>, your composition and display settings
			(theme and text size) are stored only in your browser’s <code>localStorage</code>—never uploaded
			to our servers.
		</p>
	</section>

	<section class="doc-card">
		<h2>2. No Tracking or Ads</h2>
		<p>
			Swara Studio does not use third-party advertising networks, behavioral tracking cookies, or
			analytics scripts.
		</p>
	</section>

	<section class="doc-card">
		<h2>3. Third-Party Audio Samples</h2>
		<p>
			When you select a real-sampled instrument (Grand Piano, Guitar, Flute, Strings), your browser
			fetches open-source audio samples directly via CDN powered by <code>smplr</code> and
			<code>MusyngKite</code> SoundFonts. Standard HTTP requests (such as your IP address) are sent
			to those sample hosts solely to deliver the audio files.
		</p>
	</section>

	<section class="doc-card">
		<h2>4. DMCA &amp; Issue Reports</h2>
		<p>
			If you voluntarily submit a report through the DMCA / Report form, the name, email, target
			reference, and details you submit are logged securely on our server solely to review and act
			on your request.
		</p>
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
	}
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 12px;
		padding: 1.35rem;
	}
	.doc-card h2 {
		margin: 0 0 0.6rem;
		font-size: 1.15rem;
		color: var(--accent);
	}
	.doc-card p {
		margin: 0;
		color: var(--text-muted);
	}
</style>
