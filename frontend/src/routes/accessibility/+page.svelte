<script lang="ts">
	import { base } from '$app/paths';
</script>

<svelte:head>
	<title>Accessibility Statement — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Accessibility Statement</h1>
	<p class="intro">
		Swara Studio is committed to providing an inclusive, barrier-free musical experience for
		<strong>blind</strong>, <strong>low-vision</strong>, <strong>keyboard-only</strong>, and
		<strong>sighted</strong> musicians. Our goal is to meet and exceed
		<strong>WCAG 2.2 Level AA</strong> (and Level AAA contrast where practical).
	</p>

	<section class="doc-card">
		<h2>1. Conformance &amp; Design Principles</h2>
		<ul>
			<li><strong>Perceivable:</strong> High-contrast themes (Dark Studio, High Contrast AAA, Soft Light), scalable text sizes (100%, 125%, 150%), clear non-color-only cues, and semantic HTML structure across every page.</li>
			<li><strong>Operable:</strong> Full keyboard operation with logical tab order, chromatic piano key navigation (<code>C3 → C#3 → D3…</code>), skip links, minimum <code>44 × 44 px</code> touch targets, and global shortcuts.</li>
			<li><strong>Understandable:</strong> Clear labels, plain-language error messages, concise onboarding guides, and predictable navigation inside the header Menu and Help Center.</li>
			<li><strong>Robust:</strong> Built with native HTML elements, WAI-ARIA landmarks, single polite <code>aria-live</code> status announcements, and statically prerendered content for fast, reliable screen-reader parsing.</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>2. Assistive Technology Support</h2>
		<ul>
			<li><strong>Screen Readers:</strong> Designed for NVDA, JAWS, VoiceOver (macOS/iOS), and TalkBack (Android).</li>
			<li><strong>Switch &amp; Voice Control:</strong> Piano keys, studio tabs, dialogs, and menu controls support standard <code>click</code>, <code>Enter</code>, and <code>Space</code> activation.</li>
			<li><strong>Low Vision &amp; Magnification:</strong> Responsive layouts designed to remain usable under browser zoom without hiding controls or overlapping text.</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>3. Accessible Studio Features</h2>
		<ul>
			<li><strong>Audible Step &amp; Note Timeline:</strong> Every parsed note and chord appears in a structured table with individual <strong>Hear</strong> audition buttons.</li>
			<li><strong>Decorative Visuals Separated:</strong> The falling-notes waterfall is marked <code>aria-hidden="true"</code> so screen readers are never flooded with animation noise.</li>
			<li><strong>Debounced Alerts:</strong> Live status announcements can be toggled on or off anytime inside the <strong>Instruments &amp; Mix</strong> tab.</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>4. Feedback &amp; Reporting Barriers</h2>
		<p>
			We continually improve accessibility. If you encounter any difficulty using Swara Studio with
			your assistive technology, please reach out through our
			<a href={`${base}/contact/`}>Contact Us page</a> or file an accessibility report on our
			<a href={`${base}/terms/`}>Terms &amp; DMCA page</a>.
		</p>
		<p class="updated">Last reviewed: December 19, 2026</p>
	</section>
</main>

<style>
	.doc-page {
		max-width: 920px;
		width: 100%;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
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
		font-size: 1.04rem;
		line-height: 1.65;
	}
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1.45rem;
	}
	.doc-card h2 {
		margin: 0 0 0.75rem;
		font-size: 1.2rem;
		color: var(--accent);
	}
	.doc-card ul {
		margin: 0;
		padding-left: 1.3rem;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.doc-card p {
		margin: 0 0 0.6rem;
		color: var(--text-muted);
		line-height: 1.65;
	}
	.updated {
		font-size: 0.84rem;
		margin-bottom: 0;
	}
	a {
		color: var(--accent);
		font-weight: 600;
	}
</style>
