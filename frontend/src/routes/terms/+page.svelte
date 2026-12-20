<script lang="ts">
	import { base } from '$app/paths';
	import { getContext } from 'svelte';
	import type { AuthUser } from '$lib/auth';

	const getUser = getContext<(() => AuthUser | null) | undefined>('studio-user');
	const user = $derived(getUser?.() ?? null);
	const accountName = $derived(user?.display_name?.trim() || user?.username?.trim() || '');
	const usernameIsEmail = $derived(Boolean(user?.username && /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(user.username.trim())));
	const accountEmail = $derived(usernameIsEmail ? user!.username.trim() : '');

	let kind = $state<'dmca' | 'copyright' | 'accessibility' | 'abuse'>('dmca');
	let manualEmail = $state('');
	let target = $state('');
	let details = $state('');
	let goodFaith = $state(false);
	let status = $state('');
	let submitting = $state(false);

	const effectiveEmail = $derived(accountEmail || manualEmail.trim());

	async function submitReport(e: SubmitEvent) {
		e.preventDefault();
		submitting = true;
		status = '';
		try {
			const res = await fetch(`${base}/api/reports`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				credentials: 'same-origin',
				body: JSON.stringify({
					kind,
					reporter_name: accountName,
					reporter_email: effectiveEmail,
					target_ref: target,
					details,
					good_faith_declaration: goodFaith
				})
			});
			const data = (await res.json()) as {
				ok?: boolean;
				id?: string;
				report_id?: string;
				error?: string;
				message?: string;
			};
			if (!res.ok) {
				status = data.error ?? 'Could not submit report.';
			} else {
				const refId = data.id ?? data.report_id ?? '';
				status = `Report received (${refId}). ${data.message ?? ''}`;
				target = '';
				details = '';
			}
		} catch {
			status = 'Could not reach the report server. Please try again later.';
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Terms, Disclaimer &amp; DMCA — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Terms of Use, Disclaimer &amp; DMCA</h1>

	<section class="doc-card">
		<h2>Digital Instrument Disclaimer</h2>
		<p>
			Swara Studio is a client-side digital instrument and music-practice tool. We do not host a
			public library of copyrighted songs. Users are solely responsible for ensuring they have the
			rights or legal permission for any melody, notation, or MIDI file they input, export, or share.
		</p>
	</section>

	<section class="doc-card">
		<h2>Open-Source Sample Attribution</h2>
		<ul>
			<li><strong>Concert Grand Piano:</strong> <code>smplr</code> / <code>SplendidGrandPiano</code></li>
			<li><strong>Electric Piano (CP80):</strong> <code>smplr</code> / <code>ElectricPiano</code></li>
			<li><strong>Bright Piano, Acoustic Guitars, Flutes, Strings:</strong> <code>MusyngKite</code> SoundFont (CC BY-SA 3.0) via <code>smplr</code></li>
		</ul>
	</section>

	<section class="doc-card">
		<h2>Submit a DMCA, Copyright, or Accessibility Report</h2>
		<form class="report-form" onsubmit={submitReport}>
			<label class="field">
				<span>Report Type</span>
				<select bind:value={kind}>
					<option value="dmca">DMCA Takedown Notice</option>
					<option value="copyright">Copyright / Attribution Issue</option>
					<option value="accessibility">Accessibility Issue</option>
					<option value="abuse">Abuse / Other</option>
				</select>
			</label>
			<label class="field">
				<span>Your Name (from your account)</span>
				<input type="text" required value={accountName} disabled />
			</label>
			{#if accountEmail}
				<label class="field">
					<span>Email (from your account)</span>
					<input type="email" required value={accountEmail} disabled />
				</label>
			{:else}
				<label class="field">
					<span>Reply Email</span>
					<input type="email" required bind:value={manualEmail} placeholder="you@example.com" />
				</label>
			{/if}
			<label class="field">
				<span>Target URL / Title / Composition ID</span>
				<input type="text" required bind:value={target} placeholder="Link or title" />
			</label>
			<label class="field">
				<span>Details</span>
				<textarea rows="4" required minlength="10" bind:value={details}></textarea>
			</label>
			{#if kind === 'dmca' || kind === 'copyright'}
				<label class="check">
					<input type="checkbox" bind:checked={goodFaith} required />
					<span>I declare in good faith that this claim is accurate and authorized.</span>
				</label>
			{/if}
			<button type="submit" class="btn btn-primary" disabled={submitting || !accountName || !effectiveEmail}>
				{submitting ? 'Submitting…' : 'Submit Report'}
			</button>
			{#if status}
				<p class="status" role="status">{status}</p>
			{/if}
		</form>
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
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 12px;
		padding: 1.35rem;
	}
	.doc-card h2 {
		margin: 0 0 0.7rem;
		font-size: 1.15rem;
		color: var(--accent);
	}
	.doc-card p,
	.doc-card ul {
		margin: 0;
		color: var(--text-muted);
	}
	.doc-card ul {
		padding-left: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}
	.report-form {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		font-size: 0.9rem;
	}
	.field input {
		background: var(--bg-input);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 0.5rem 0.65rem;
		min-height: 44px;
		font: inherit;
	}
	.field input:disabled {
		opacity: 0.75;
		cursor: not-allowed;
		pointer-events: none;
	}
	.check {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
		min-height: 44px;
		font-size: 0.88rem;
	}
	.check input {
		width: 20px;
		height: 20px;
		accent-color: var(--accent);
	}
	.status {
		margin: 0;
		font-weight: 600;
		color: var(--secondary);
	}
</style>
