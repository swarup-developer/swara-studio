<script lang="ts">
	import { tick } from 'svelte';
	import { base } from '$app/paths';
	import { goto } from '$app/navigation';
	import { fetchCurrentUser, setStoredToken } from '$lib/auth';
	import { loadGoogleIdentity, waitForGoogleButton } from '$lib/googleSignIn';

	let mode = $state<'login' | 'register'>('login');
	let username = $state('');
	let displayName = $state('');
	let password = $state('');
	let busy = $state(false);
	let errorText = $state('');
	let googleSlot: HTMLDivElement;
	let googleState = $state<'loading' | 'ready' | 'unconfigured' | 'unavailable'>('loading');
	let googleMessage = $state('Loading Google Sign-In...');
	let googleAttempt: AbortController | undefined;
	let active = true;

	async function finishAuth(token?: string) {
		if (token) setStoredToken(token);
		const params = new URLSearchParams(location.search);
		const next = params.get('next');
		let pendingHash = '';
		try {
			pendingHash = sessionStorage.getItem('swara-pending-hash') ?? '';
			sessionStorage.removeItem('swara-pending-hash');
		} catch {
			// ignore
		}
		const safeNext = next && next.startsWith('/') && !next.startsWith('//') && !/[\\\u0000-\u0020\u007f]/.test(next) && new URL(next, location.origin).origin === location.origin ? next : `${base}/`;
		await goto(`${safeNext}${safeNext.includes('#') ? '' : pendingHash}`, { replaceState: true });
	}

	async function submitForm(e: SubmitEvent) {
		e.preventDefault();
		if (busy) return;
		errorText = '';
		busy = true;
		try {
			const endpoint = mode === 'login' ? `${base}/api/auth/login` : `${base}/api/auth/register`;
			const payload =
				mode === 'login'
					? { username: username.trim(), password }
					: { username: username.trim(), display_name: displayName.trim(), password };
			const res = await fetch(endpoint, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify(payload)
			});
			const data = await res.json();
			if (!res.ok) {
				errorText = data.error ?? 'Authentication failed.';
				return;
			}
			await finishAuth(data.token);
		} catch {
			errorText = 'Could not reach the server. Please retry.';
		} finally {
			busy = false;
		}
	}

	async function handleGoogleCredential(idToken: string) {
		if (busy) return;
		errorText = '';
		busy = true;
		try {
			const res = await fetch(`${base}/api/auth/google`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ id_token: idToken })
			});
			const data = await res.json();
			if (!res.ok) {
				errorText = data.error ?? 'Google sign-in failed.';
				return;
			}
			await finishAuth(data.token);
		} catch {
			errorText = 'Google sign-in could not be completed.';
		} finally {
			busy = false;
		}
	}

	async function initializeGoogle() {
		googleAttempt?.abort();
		const attempt = new AbortController();
		googleAttempt = attempt;
		const signal = attempt.signal;
		googleState = 'loading';
		googleMessage = 'Loading Google Sign-In...';
		await tick();
		googleSlot?.replaceChildren();
		try {
			const response = await fetch(`${base}/api/auth/providers`, {
				cache: 'no-store',
				signal: AbortSignal.any([signal, AbortSignal.timeout(10_000)])
			});
			if (!response.ok) throw new Error('Could not reach the sign-in service.');
			const provider = await response.json() as { google?: boolean; google_client_id?: string | null };
			if (signal.aborted || !active) return;
			if (!provider.google || !provider.google_client_id) {
				googleState = 'unconfigured';
				googleMessage = 'Google Sign-In has not been configured on the server. You can still sign in or create an account with email and password.';
				return;
			}
			const identity = await loadGoogleIdentity();
			if (signal.aborted || !active || !googleSlot) return;
			identity.initialize({
				client_id: provider.google_client_id,
				auto_select: false,
				callback: ({ credential }) => {
					if (active && !signal.aborted && credential) void handleGoogleCredential(credential);
				}
			});
			identity.renderButton(googleSlot, {
				theme: 'outline',
				size: 'large',
				width: Math.max(180, Math.min(320, googleSlot.clientWidth || 320)),
				text: 'continue_with'
			});
			await waitForGoogleButton(googleSlot, signal);
			if (!signal.aborted && active) googleState = 'ready';
		} catch (error) {
			if (signal.aborted || !active) return;
			googleSlot?.replaceChildren();
			googleState = 'unavailable';
			googleMessage = (error instanceof Error ? error.message : 'Google Sign-In could not load.') + ' Please retry or use email and password.';
		}
	}

	let started = false;
	$effect(() => {
		if (started) return;
		started = true;
		active = true;
		if (new URLSearchParams(location.search).get('mode') === 'register') mode = 'register';
		void (async () => {
			const existing = await fetchCurrentUser();
			if (!active) return;
			if (existing) {
				await finishAuth('');
				return;
			}
			await initializeGoogle();
		})();
		return () => {
			active = false;
			googleAttempt?.abort();
		};
	});

</script>

<svelte:head>
	<title>{mode === 'login' ? 'Sign In' : 'Create Account'} — Swara Studio</title>
</svelte:head>

<main class="auth-shell">
	<section class="auth-card" aria-labelledby="auth-title">
		<div class="brand-row">
			<img class="brand-logo" src={`${base}/logo-192.png`} alt="" width="44" height="44" />
			<div>
				<h1 id="auth-title">Swara Studio</h1>
				<p>{mode === 'login' ? 'Sign in to access your music studio' : 'Create your free account'}</p>
			</div>
		</div>

		<div class="mode-tabs" role="tablist" aria-label="Authentication mode">
			<button
				type="button"
				role="tab"
				aria-selected={mode === 'login'}
				class:active={mode === 'login'}
				onclick={() => { mode = 'login'; errorText = ''; }}
			>
				Sign In
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mode === 'register'}
				class:active={mode === 'register'}
				onclick={() => { mode = 'register'; errorText = ''; }}
			>
				Create Account
			</button>
		</div>

		{#if errorText}
			<p class="auth-error" role="alert">{errorText}</p>
		{/if}

		<form onsubmit={submitForm}>
			{#if mode === 'register'}
				<label class="field">
					<span>Full Name</span>
					<input type="text" required minlength="2" bind:value={displayName} autocomplete="name" placeholder="Your name" />
				</label>
			{/if}

			<label class="field">
				<span>{mode === 'login' ? 'Email or Username' : 'Email or Username'}</span>
				<input
					type="text"
					required
					minlength="3"
					bind:value={username}
					autocomplete="username"
					placeholder="you@example.com"
				/>
			</label>

			<label class="field">
				<span>Password</span>
				<input
					type="password"
					required
					minlength={mode === 'register' ? 8 : 1}
					bind:value={password}
					autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
					placeholder={mode === 'register' ? 'Minimum 8 characters' : 'Your password'}
				/>
			</label>

			<button type="submit" class="btn btn-primary submit-btn" disabled={busy}>
				{busy ? 'Please wait...' : mode === 'login' ? 'Sign In' : 'Create Account'}
			</button>
		</form>

		<div class="divider"><span>or</span></div>

		<div class="google-wrap">
			<div class="google-slot" bind:this={googleSlot}></div>
			{#if googleState !== 'ready'}
				<button type="button" class="btn google-placeholder" disabled aria-describedby="google-status">
					Continue with Google
				</button>
				<p id="google-status" class="google-note" role="status">{googleMessage}</p>
				{#if googleState === 'unavailable' || googleState === 'unconfigured'}
					<button type="button" class="btn btn-ghost" onclick={() => void initializeGoogle()}>Retry Google Sign-In</button>
				{/if}
			{/if}
		</div>

		<p class="legal-note">
			By continuing, you agree to our <a href={`${base}/terms/`}>Terms</a> and
			<a href={`${base}/privacy/`}>Privacy Policy</a>.
		</p>
	</section>
</main>

<style>
	.auth-shell {
		min-height: calc(100vh - 120px);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 2rem 1rem;
	}
	.auth-card {
		width: 100%;
		max-width: 420px;
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 18px;
		padding: 1.8rem;
		display: flex;
		flex-direction: column;
		gap: 1.1rem;
	}
	.brand-row {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}
	.brand-logo {
		width: 44px;
		height: 44px;
		border-radius: 11px;
		object-fit: cover;
		flex-shrink: 0;
		border: 1px solid var(--border);
	}
	.brand-row h1 {
		margin: 0;
		font-size: 1.45rem;
	}
	.brand-row p {
		margin: 0.15rem 0 0;
		color: var(--text-muted);
		font-size: 0.92rem;
	}
	.mode-tabs {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 0.4rem;
		background: var(--bg-input);
		padding: 0.25rem;
		border-radius: 10px;
		border: 1px solid var(--border);
	}
	.mode-tabs button {
		border: 0;
		background: transparent;
		color: var(--text-muted);
		padding: 0.5rem;
		border-radius: 8px;
		font-weight: 600;
		cursor: pointer;
	}
	.mode-tabs button.active {
		background: var(--bg-elev);
		color: var(--text);
		box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
	}
	form {
		display: flex;
		flex-direction: column;
		gap: 0.85rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		font-size: 0.9rem;
	}
	.submit-btn {
		margin-top: 0.25rem;
		width: 100%;
		justify-content: center;
	}
	.auth-error {
		margin: 0;
		padding: 0.65rem 0.8rem;
		border-radius: 8px;
		border: 1px solid #ef4444;
		color: #fca5a5;
		font-size: 0.9rem;
	}
	.divider {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		color: var(--text-muted);
		font-size: 0.82rem;
		text-transform: uppercase;
		letter-spacing: 0.06em;
	}
	.divider::before,
	.divider::after {
		content: '';
		flex: 1;
		height: 1px;
		background: var(--border);
	}
	.google-wrap {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.4rem;
	}
	.google-slot {
		width: 100%;
		display: flex;
		justify-content: center;
	}
	.google-placeholder {
		width: 100%;
		max-width: 320px;
		min-height: 40px;
		justify-content: center;
	}
	.google-note {
		margin: 0;
		font-size: 0.82rem;
		color: var(--text-muted);
		text-align: center;
	}
	.legal-note {
		margin: 0;
		font-size: 0.8rem;
		color: var(--text-muted);
		text-align: center;
	}
</style>
