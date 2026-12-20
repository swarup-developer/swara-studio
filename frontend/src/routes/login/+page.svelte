<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import { goto } from '$app/navigation';
	import { fetchCurrentUser, setStoredToken } from '$lib/auth';

	let mode = $state<'login' | 'register'>('login');
	let username = $state('');
	let displayName = $state('');
	let password = $state('');
	let busy = $state(false);
	let errorText = $state('');
	let googleClientId = $state<string | null>(null);
	let googleReady = $state(false);

	type GoogleWindow = Window & {
		google?: {
			accounts?: {
				id?: {
					initialize: (opts: { client_id: string; callback: (r: { credential: string }) => void }) => void;
					renderButton: (el: HTMLElement, opts: Record<string, unknown>) => void;
				};
			};
		};
	};

	async function finishAuth(token: string) {
		setStoredToken(token);
		const params = new URLSearchParams(location.search);
		const next = params.get('next');
		const safeNext = next && next.startsWith('/') && !next.startsWith('//') ? next : `${base}/`;
		await goto(safeNext, { replaceState: true });
	}

	async function submitForm(e: SubmitEvent) {
		e.preventDefault();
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

	onMount(async () => {
		const existing = await fetchCurrentUser();
		if (existing) {
			await goto(`${base}/`, { replaceState: true });
			return;
		}
		try {
			const res = await fetch(`${base}/api/auth/providers`, { cache: 'no-store' });
			if (res.ok) {
				const d = (await res.json()) as { google: boolean; google_client_id?: string | null };
				if (d.google && d.google_client_id) {
					googleClientId = d.google_client_id;
					const script = document.createElement('script');
					script.src = 'https://accounts.google.com/gsi/client';
					script.async = true;
					script.defer = true;
					script.onload = () => {
						const slot = document.getElementById('google-btn-slot');
						const g = (window as GoogleWindow).google;
						if (g?.accounts?.id && slot && googleClientId) {
							g.accounts.id.initialize({
								client_id: googleClientId,
								callback: (r: { credential: string }) => void handleGoogleCredential(r.credential)
							});
							g.accounts.id.renderButton(slot, {
								theme: 'outline',
								size: 'large',
								width: 320,
								text: 'continue_with'
							});
							googleReady = true;
						}
					};
					document.head.appendChild(script);
				}
			}
		} catch {
			// ignore provider fetch failure
		}
	});
</script>

<svelte:head>
	<title>{mode === 'login' ? 'Sign In' : 'Create Account'} — Swara Studio</title>
</svelte:head>

<main class="auth-shell">
	<section class="auth-card" aria-labelledby="auth-title">
		<div class="brand-row">
			<span class="brand-mark" aria-hidden="true">♪</span>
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
			<div id="google-btn-slot"></div>
			{#if !googleReady}
				<p class="google-note">
					{googleClientId
						? 'Loading Google Sign-In...'
						: 'Google Sign-In is ready to activate — set GOOGLE_CLIENT_ID on the server to enable.'}
				</p>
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
		background: var(--bg-panel);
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
