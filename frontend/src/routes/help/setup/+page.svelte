<script lang="ts">
	import { base } from '$app/paths';

	let token = $state('');
	let checking = $state(true);
	let valid = $state(false);
	let username = $state('');
	let displayName = $state('');
	let role = $state('');
	let error = $state('');

	let password = $state('');
	let confirmPassword = $state('');
	let submitting = $state(false);
	let done = $state(false);
	let doneMsg = $state('');

	async function verifyToken(tok: string) {
		checking = true;
		error = '';
		try {
			const res = await fetch(`${base}/api/auth/setup-info`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: tok }) });
			const data = (await res.json()) as {
				valid?: boolean;
				username?: string;
				display_name?: string;
				role?: string;
				error?: string;
			};
			if (!res.ok || !data.valid) {
				valid = false;
				error = data.error ?? 'This temporary setup link has already been used or is invalid.';
			} else {
				valid = true;
				username = data.username ?? '';
				displayName = data.display_name ?? '';
				role = data.role ?? '';
			}
		} catch {
			valid = false;
			error = 'Could not verify setup link. Please try again.';
		} finally {
			checking = false;
		}
	}

	async function submitPassword(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		if (password.length < 8) {
			error = 'Password must be at least 8 characters.';
			return;
		}
		if (password !== confirmPassword) {
			error = 'Passwords do not match.';
			return;
		}
		submitting = true;
		try {
			const res = await fetch(`${base}/api/auth/setup`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ token, password })
			});
			const data = (await res.json()) as { ok?: boolean; message?: string; error?: string };
			if (!res.ok) {
				error = data.error ?? 'Could not set password.';
				if (res.status === 410) valid = false;
			} else {
				done = true;
				valid = false;
				doneMsg = data.message ?? 'Password set and link permanently deactivated!';
			}
		} catch {
			error = 'Could not reach the server.';
		} finally {
			submitting = false;
		}
	}

	let started = false;
	$effect(() => {
		if (started) return;
		started = true;
		const params = new URLSearchParams(location.search);
		token = new URLSearchParams(location.hash.slice(1)).get('token') ?? params.get('token') ?? '';
		if (token) history.replaceState(history.state, '', location.pathname);
		if (!token) {
			checking = false;
			valid = false;
			error = 'Missing setup token in this link.';
		} else {
			void verifyToken(token);
		}
	});
</script>

<svelte:head>
	<title>Set Your Password — Swara Studio</title>
</svelte:head>

<main class="setup-wrap">
	<section class="card">
		<h1>Set Your Password</h1>

		{#if checking}
			<p class="muted">Verifying your one-time setup link…</p>
		{:else if done}
			<p class="ok" role="status">{doneMsg}</p>
			<p class="muted">You can now sign in with username <strong>{username}</strong> and your new password.</p>
			<a class="btn btn-primary link-btn" href={`${base}/admin/`}>Go to Sign In</a>
		{:else if !valid}
			<p class="err" role="alert">{error}</p>
			<p class="muted">For security, each temporary setup link works only once and then deactivates automatically. If your browser removed <code>?token=</code> from the address bar, paste your token below:</p>
			<form class="form" onsubmit={(e) => { e.preventDefault(); if (token.trim()) void verifyToken(token.trim()); }}>
				<label class="field">
					<span>Setup Token</span>
					<input type="text" required bind:value={token} placeholder="Paste your one-time token" />
				</label>
				<button type="submit" class="btn btn-secondary">Verify Token</button>
			</form>
			<a class="btn btn-ghost link-btn" href={`${base}/help/`}>← Back to Help Center</a>
		{:else}
			<p class="muted">
				Setting password for <strong>{displayName}</strong> (username: <code>{username}</code>, role: <code>{role}</code>).
				Once submitted, this temporary link will immediately deactivate.
			</p>
			<form class="form" onsubmit={submitPassword}>
				<label class="field">
					<span>New Password (min 8 characters)</span>
					<input type="password" required minlength="8" bind:value={password} autocomplete="new-password" />
				</label>
				<label class="field">
					<span>Confirm New Password</span>
					<input type="password" required minlength="8" bind:value={confirmPassword} autocomplete="new-password" />
				</label>
				<button type="submit" class="btn btn-primary" disabled={submitting}>
					{submitting ? 'Saving…' : 'Set Password & Deactivate Link'}
				</button>
				{#if error}
					<p class="err" role="alert">{error}</p>
				{/if}
			</form>
		{/if}
	</section>
</main>

<style>
	.setup-wrap {
		max-width: 520px;
		width: 100%;
		margin: 0 auto;
		padding: 3rem 1.25rem;
	}
	.card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.75rem;
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}
	h1 {
		margin: 0;
		font-size: 1.6rem;
	}
	.form {
		display: flex;
		flex-direction: column;
		gap: 0.85rem;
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
		padding: 0.55rem 0.7rem;
		min-height: 44px;
		font: inherit;
	}
	.link-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		text-decoration: none;
	}
	.muted {
		color: var(--text-muted);
		margin: 0;
	}
	.ok {
		margin: 0;
		color: var(--secondary);
		font-weight: 700;
	}
	.err {
		margin: 0;
		color: #ff6b6b;
		font-weight: 600;
	}
</style>
