<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import { goto } from '$app/navigation';
	import { clearStoredToken, fetchAuthStatus, logoutCurrentUser, type AuthUser } from '$lib/auth';

	let user = $state<AuthUser | null>(null);
	let displayName = $state('');
	let currentPassword = $state('');
	let newPassword = $state('');
	let confirmPassword = $state('');
	let statusText = $state('');
	let errorText = $state('');
	let busy = $state(false);
	interface CloudProject {
		id: string;
		title: string;
		notes: string;
		instrument: string;
		bpm: number;
		sargam_root: number;
		transpose?: number;
		updated_at: number;
	}
	let projects = $state<CloudProject[]>([]);
	let projectsError = $state('');

	async function loadProjects() {
		projectsError = '';
		try {
			const res = await fetch(`${base}/api/projects`, {
				credentials: 'same-origin',
				cache: 'no-store'
			});
			if (!res.ok) {
				projectsError = 'Could not load your saved cloud projects. Please retry.';
				return;
			}
			projects = (await res.json()) as CloudProject[];
		} catch {
			projectsError = 'Network error while loading cloud projects.';
		}
	}

	async function deleteProject(id: string) {
		const target = projects.find((p) => p.id === id);
		if (!confirm(`Delete "${target?.title ?? 'this project'}" permanently?`)) return;
		errorText = '';
		try {
			const res = await fetch(`${base}/api/projects/${encodeURIComponent(id)}`, {
				method: 'DELETE',
				credentials: 'same-origin'
			});
			if (!res.ok) {
				const d = await res.json().catch(() => ({}));
				errorText = d.error ?? 'Failed to delete project.';
				return;
			}
			projects = projects.filter((p) => p.id !== id);
			statusText = 'Project deleted.';
		} catch {
			errorText = 'Network error while deleting project.';
		}
	}

	function projectStudioLink(p: CloudProject): string {
		try {
			const payload = btoa(
				unescape(encodeURIComponent(JSON.stringify({ n: p.notes, b: p.bpm, i: p.instrument, t: p.transpose ?? 0, r: p.sargam_root })))
			);
			return `${base}/studio/#score=${payload}`;
		} catch {
			return `${base}/studio/`;
		}
	}

	const initials = $derived(
		(user?.display_name ?? 'U')
			.split(/\s+/)
			.filter(Boolean)
			.slice(0, 2)
			.map((p) => p[0]?.toUpperCase() ?? '')
			.join('') || 'U'
	);

	async function saveProfile(e: SubmitEvent) {
		e.preventDefault();
		if (busy) return;
		busy = true;
		statusText = '';
		errorText = '';
		try {
			const res = await fetch(`${base}/api/auth/profile`, {
				method: 'POST',
				credentials: 'same-origin',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ display_name: displayName.trim() })
			});
			const d = await res.json();
			if (!res.ok) {
				if (res.status === 401) {
					const st = await fetchAuthStatus();
					if (!st.transientError && !st.user) { clearStoredToken(); await goto(`${base}/login/`); return; }
				}
				errorText = d.error ?? 'Could not update profile.';
				return;
			}
			user = user ? { ...user, display_name: d.display_name } : null;
			window.dispatchEvent(new Event('swara-auth-changed'));
			statusText = 'Profile updated.';
		} catch {
			errorText = 'Network error while saving profile.';
		} finally {
			busy = false;
		}
	}

	async function savePassword(e: SubmitEvent) {
		e.preventDefault();
		if (busy) return;
		if (newPassword !== confirmPassword) {
			errorText = 'New password and confirmation do not match.';
			return;
		}
		busy = true;
		statusText = '';
		errorText = '';
		try {
			const res = await fetch(`${base}/api/auth/password`, {
				method: 'POST',
				credentials: 'same-origin',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					current_password: currentPassword,
					new_password: newPassword
				})
			});
			const d = await res.json();
			if (!res.ok) {
				if (res.status === 401) {
					const st = await fetchAuthStatus();
					if (!st.transientError && !st.user) { clearStoredToken(); await goto(`${base}/login/`); return; }
				}
				errorText = d.error ?? 'Could not update password.';
				return;
			}
			currentPassword = '';
			newPassword = '';
			confirmPassword = '';
			if (user) user = { ...user, has_password: true };
			statusText = 'Password updated successfully. Other sessions have been signed out.';
		} catch {
			errorText = 'Network error while changing password.';
		} finally {
			busy = false;
		}
	}

	async function handleSignOut() {
		busy = true;
		errorText = '';
		const ok = await logoutCurrentUser();
		busy = false;
		if (!ok) {
			errorText = 'Could not sign out cleanly. Please check your connection and try again.';
			return;
		}
		await goto(`${base}/login/`, { replaceState: true });
	}

	async function syncProfile() {
		const { user: u, transientError } = await fetchAuthStatus();
		if (transientError) {
			errorText = 'Could not verify your session due to a temporary connection issue. Please refresh.';
			return;
		}
		if (!u) {
			user = null;
			projects = [];
			await goto(`${base}/login/?next=${encodeURIComponent(`${base}/profile/`)}`, { replaceState: true });
			return;
		}
		const changedUser = user?.username !== u.username;
		user = u;
		displayName = u.display_name;
		if (changedUser) await loadProjects();
	}

	onMount(() => {
		void syncProfile();
		const onAuth = () => void syncProfile();
		window.addEventListener('swara-auth-changed', onAuth);
		return () => window.removeEventListener('swara-auth-changed', onAuth);
	});
</script>

<svelte:head>
	<title>My Profile — Swara Studio</title>
</svelte:head>

<main class="profile-wrap">
	{#if user}
		<header class="profile-hero">
			<div class="avatar" aria-hidden="true">{initials}</div>
			<div class="hero-meta">
				<h1>{user.display_name}</h1>
				<p class="muted">
					<code>{user.username}</code>
					<span class="role-badge">{user.role}</span>
				</p>
				{#if user.created_at && user.created_at > 0}
					<small class="muted">Member since {new Date(user.created_at * 1000).toLocaleDateString()}</small>
				{/if}
			</div>
			<button type="button" class="btn" disabled={busy} onclick={() => void handleSignOut()}>
				Sign Out
			</button>
		</header>

		{#if statusText}<p class="msg ok" role="status">{statusText}</p>{/if}
		{#if errorText}<p class="msg err" role="alert">{errorText}</p>{/if}

		<div class="profile-grid">
			<section class="panel" aria-labelledby="edit-profile-heading">
				<h2 id="edit-profile-heading">Profile Details</h2>
				<form onsubmit={saveProfile}>
					<label class="field">
						<span>Display Name</span>
						<input type="text" required minlength="2" maxlength="80" bind:value={displayName} />
					</label>
					<label class="field">
						<span>Email / Username</span>
						<input type="text" value={user.username} disabled />
					</label>
					<button type="submit" class="btn btn-primary" disabled={busy}>Save Profile</button>
				</form>
			</section>

			<section class="panel" aria-labelledby="password-heading">
				<h2 id="password-heading">{user.has_password ? 'Change Password' : 'Set a Password'}</h2>
				<form onsubmit={savePassword}>
					{#if user.has_password}
						<label class="field">
							<span>Current Password</span>
							<input type="password" required bind:value={currentPassword} autocomplete="current-password" />
						</label>
					{:else}
						<p class="muted">You signed in with Google. You can optionally set a password for email/password login too.</p>
					{/if}
					<label class="field">
						<span>New Password</span>
						<input type="password" required minlength="8" maxlength="200" bind:value={newPassword} autocomplete="new-password" placeholder="Minimum 8 characters" />
					</label>
					<label class="field">
						<span>Confirm New Password</span>
						<input type="password" required minlength="8" maxlength="200" bind:value={confirmPassword} autocomplete="new-password" />
					</label>
					<button type="submit" class="btn btn-primary" disabled={busy}>
						{user.has_password ? 'Update Password' : 'Set Password'}
					</button>
				</form>
			</section>
		</div>

		<section class="panel" aria-labelledby="projects-heading">
			<h2 id="projects-heading">Saved Cloud Projects ({projects.length})</h2>
			{#if projectsError}
				<p class="msg err" role="alert">{projectsError}</p>
				<button type="button" class="btn" onclick={() => void loadProjects()}>Retry</button>
			{:else if projects.length === 0}
				<p class="muted">No saved cloud projects yet. Open Live Studio to compose and save your melodies to your account.</p>
			{:else}
				<ul class="quick-links" style="list-style:none;padding:0;margin:0;flex-direction:column;">
					{#each projects as p (p.id)}
						<li style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:0.75rem;padding:0.7rem 0.9rem;border-radius:10px;background:var(--bg-input);border:1px solid var(--border);">
							<div>
								<strong>{p.title}</strong>
								<small class="muted" style="display:block;">{p.instrument} • {p.bpm} BPM • Updated {new Date(p.updated_at * 1000).toLocaleDateString()}</small>
							</div>
							<div style="display:flex;gap:0.5rem;">
								<a class="btn btn-primary" href={projectStudioLink(p)}>Open in Studio</a>
								<button type="button" class="btn" onclick={() => void deleteProject(p.id)}>Delete</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}
		</section>

		<section class="panel" aria-labelledby="quick-links-heading">
			<h2 id="quick-links-heading">Quick Links</h2>
			<div class="quick-links">
				<a class="btn btn-secondary" href={`${base}/studio/`}>Open Live Studio</a>
				<a class="btn" href={`${base}/downloads/`}>Download Center</a>
				<a class="btn" href={`${base}/settings/`}>Settings &amp; Cache</a>
				{#if user.role === 'owner' || user.role === 'writer' || user.role === 'reader'}
					<a class="btn" href={`${base}/admin/`}>Admin Console</a>
				{/if}
			</div>
		</section>
	{:else if errorText}
		<section class="panel" role="alert">
			<p class="msg err">{errorText}</p>
			<div class="quick-links">
				<button type="button" class="btn btn-primary" onclick={() => location.reload()}>Retry</button>
				<a class="btn" href={`${base}/login/`}>Sign In</a>
			</div>
		</section>
	{:else}
		<p class="muted" role="status">Loading profile...</p>
	{/if}
</main>

<style>
	.profile-wrap {
		max-width: 920px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.4rem;
	}
	.profile-hero {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 1.1rem;
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.35rem 1.5rem;
	}
	.avatar {
		width: 58px;
		height: 58px;
		border-radius: 50%;
		background: var(--accent);
		color: #000;
		font-weight: 800;
		font-size: 1.25rem;
		display: grid;
		place-items: center;
		flex-shrink: 0;
	}
	.hero-meta {
		flex: 1;
		min-width: 200px;
	}
	.hero-meta h1 {
		margin: 0;
		font-size: 1.5rem;
	}
	.role-badge {
		display: inline-block;
		margin-left: 0.45rem;
		padding: 0.12rem 0.5rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		font-size: 0.72rem;
		text-transform: uppercase;
		font-weight: 700;
		color: var(--accent);
	}
	.profile-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
		gap: 1.25rem;
	}
	.panel {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.35rem;
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
	}
	.panel h2 {
		margin: 0;
		font-size: 1.15rem;
	}
	form {
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		font-size: 0.9rem;
	}
	.msg {
		margin: 0;
		padding: 0.75rem 1rem;
		border-radius: 10px;
		background: var(--bg-panel);
	}
	.msg.ok {
		border: 1px solid var(--accent);
	}
	.msg.err {
		border: 1px solid #ef4444;
		color: #fca5a5;
	}
	.quick-links {
		display: flex;
		flex-wrap: wrap;
		gap: 0.7rem;
	}
	.muted {
		margin: 0.15rem 0 0;
		color: var(--text-muted);
	}
</style>
