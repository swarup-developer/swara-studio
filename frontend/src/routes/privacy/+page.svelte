<script lang="ts">
	import { base } from '$app/paths';
</script>

<svelte:head>
	<title>Privacy Policy — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Privacy Policy</h1>
	<p class="intro">Last updated: December 2026 — Clear, plain-language explanation of how Swara Studio protects your data.</p>

	<section class="doc-card">
		<h2>1. Overview</h2>
		<p>
			Swara Studio is built to respect your privacy. We only collect the minimum information needed
			to keep your account secure, save your work when you choose to sync it, and respond to your
			support messages. We <strong>never sell your personal data</strong> and do not run third-party
			advertising trackers.
		</p>
	</section>

	<section class="doc-card">
		<h2>2. Information We Collect</h2>
		<ul>
			<li>
				<strong>Account details:</strong> When you create an account or sign in (including via
				Google Sign-In), we store your username/email, display name, role, account creation time,
				and — if you set a password — a secure cryptographic password hash (never your plain-text
				password).
			</li>
			<li>
				<strong>Saved projects:</strong> Notes and compositions you choose to save to your account
				are stored on our server so you can open them across devices. Local drafts stay in your
				browser’s <code>localStorage</code>.
			</li>
			<li>
				<strong>Support &amp; contact messages:</strong> When you submit the Contact Us form or a
				DMCA/issue report, we save your account name, reply email, selected category/subcategory,
				and message solely to review and respond to your request.
			</li>
			<li>
				<strong>Display preferences:</strong> Your chosen theme, text size, and studio settings are
				stored locally in your browser.
			</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>3. Sign-In Sessions &amp; Cookies</h2>
		<p>
			We use a single essential session cookie (<code>HttpOnly</code>, <code>Secure</code>,
			<code>SameSite=Lax</code>) to keep you signed in securely. We do <strong>not</strong> use
			advertising cookies, cross-site tracking pixels, or behavioral profiling.
		</p>
	</section>

	<section class="doc-card">
		<h2>4. Local Audio Processing &amp; Sample Cache</h2>
		<p>
			All note parsing, playback, MIDI extraction, Pitch Tuner microphone analysis, Beat Maker
			sequencing, and WAV rendering happen <strong>directly in your browser</strong>. Microphone
			audio used by the Pitch Tuner is never recorded or uploaded to our servers.
		</p>
		<p>
			When you play instruments or download offline packs in the Download Center, audio recordings
			(such as the Salamander Yamaha C5 Grand Piano) are cached locally in your browser’s Cache
			Storage so they load quickly and work offline. You can clear this cache at any time from
			<strong>Settings</strong>.
		</p>
	</section>

	<section class="doc-card">
		<h2>5. Third-Party Services</h2>
		<p>
			A few optional features connect directly from your browser to external providers:
		</p>
		<ul>
			<li>
				<strong>Google Sign-In:</strong> Used only if you choose to sign in with Google. Google
				shares your basic identity (name and email) according to your Google account settings.
			</li>
			<li>
				<strong>Open-source audio CDNs:</strong> Some optional instruments (such as Bright Piano,
				Guitar, Flute, and Strings) load public soundfont files via <code>smplr</code> /
				<code>MusyngKite</code> CDNs. Those hosts receive standard HTTP request information (such
				as your IP address) only to deliver the audio files.
			</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>6. Security &amp; Data Retention</h2>
		<p>
			We protect accounts using hashed passwords, rate-limiting on authentication and form
			endpoints, and HTTP-only session cookies. We keep your account data while your account is
			active, and support/contact messages only as long as needed to resolve your request and
			maintain security records.
		</p>
	</section>

	<section class="doc-card">
		<h2>7. Your Rights &amp; Choices</h2>
		<ul>
			<li>Access or update your profile and password anytime in <a href={`${base}/profile/`}>My Profile</a>.</li>
			<li>Clear local drafts, display settings, and cached instrument recordings anytime in <a href={`${base}/settings/`}>Settings</a>.</li>
			<li>Request a copy of your data or ask us to delete your account via <a href={`${base}/contact/`}>Contact Us</a> (choose <em>Account &amp; Sign In → Account Deletion Request</em> or <em>Privacy &amp; Legal → Data Request / Removal</em>).</li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>8. Children’s Privacy</h2>
		<p>
			Swara Studio is not intended for children under 13 without a parent or guardian’s consent. If
			you believe a child has created an account or submitted personal information without
			permission, please contact us so we can promptly remove it.
		</p>
	</section>

	<section class="doc-card">
		<h2>9. Policy Updates &amp; Contact</h2>
		<p>
			If we make meaningful changes to this policy, we will update the date at the top of this page.
			For any privacy question, reach out through our <a href={`${base}/contact/`}>Contact Us</a> page.
		</p>
	</section>
</main>

<style>
	.doc-page {
		max-width: 920px;
		width: 100%;
		margin: 0 auto;
		padding: 2rem 1.25rem 3rem;
		display: flex;
		flex-direction: column;
		gap: 1.1rem;
	}
	h1 {
		margin: 0;
		font-size: 2rem;
	}
	.intro {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.55;
	}
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1.35rem 1.5rem;
	}
	.doc-card h2 {
		margin: 0 0 0.6rem;
		font-size: 1.12rem;
		color: var(--accent);
	}
	.doc-card p {
		margin: 0 0 0.65rem;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.doc-card p:last-child {
		margin-bottom: 0;
	}
	.doc-card ul {
		margin: 0;
		padding-left: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.doc-card a {
		color: var(--accent);
		font-weight: 600;
		text-decoration: none;
	}
	.doc-card a:hover {
		text-decoration: underline;
	}
</style>
