<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import { goto } from '$app/navigation';
	import {
		SAMPLE_PACK_CATALOG,
		fetchAvailableBanks,
		getPackCacheStatus,
		removePackFromCache,
		clearAllSampleCaches,
		clearAppAndSampleCaches,
		getStorageEstimate,
		formatBytes,
		type PackCacheStatus
	} from '$lib/sampleCache';
	import { fetchCurrentUser, logoutCurrentUser, type AuthUser } from '$lib/auth';

	let theme = $state<'dark' | 'high-contrast' | 'light'>('dark');
	let scale = $state<'100' | '125' | '150'>('100');
	let user = $state<AuthUser | null>(null);
	let storage = $state<{ usageBytes: number; quotaBytes: number } | null>(null);
	let cachedPacks = $state<PackCacheStatus[]>([]);
	let statusText = $state('');
	let busy = $state(false);

	async function refreshStorage() {
		storage = await getStorageEstimate();
		try {
			const banks = await fetchAvailableBanks();
			const rows: PackCacheStatus[] = [];
			for (const b of banks) {
				const st = await getPackCacheStatus(b.id, b.manifest);
				if (st.cachedFiles > 0) rows.push(st);
			}
			cachedPacks = rows;
		} catch {
			cachedPacks = [];
		}
	}

	function applyAppearance() {
		if (typeof document === 'undefined') return;
		document.documentElement.dataset.theme = theme;
		document.documentElement.dataset.scale = scale;
		localStorage.setItem('swara-theme', theme);
		localStorage.setItem('swara-scale', scale);
		window.dispatchEvent(new Event('swara-appearance-changed'));
		statusText = 'Display settings saved.';
	}

	async function handleRemovePack(pack: PackCacheStatus) {
		busy = true;
		try {
			const removed = await removePackFromCache(pack.id, pack.manifestUrl);
			statusText = `Removed ${removed} cached files for ${SAMPLE_PACK_CATALOG[pack.id]?.name ?? pack.id}.`;
			await refreshStorage();
		} finally {
			busy = false;
		}
	}

	async function handleClearAudioCache() {
		busy = true;
		try {
			const removed = await clearAllSampleCaches();
			statusText = `Cleared ${removed} cached audio files from browser storage.`;
			await refreshStorage();
		} finally {
			busy = false;
		}
	}

	async function handleClearAllCaches() {
		busy = true;
		try {
			await clearAppAndSampleCaches();
			statusText = 'Cleared all Swara Studio offline audio and app caches.';
			await refreshStorage();
		} finally {
			busy = false;
		}
	}

	async function handleLogout() {
		busy = true;
		await logoutCurrentUser();
		await goto(`${base}/login/`, { replaceState: true });
	}

	onMount(async () => {
		try {
			const savedTheme = localStorage.getItem('swara-theme') as typeof theme | null;
			const savedScale = localStorage.getItem('swara-scale') as typeof scale | null;
			if (savedTheme === 'dark' || savedTheme === 'high-contrast' || savedTheme === 'light') {
				theme = savedTheme;
			}
			if (savedScale === '100' || savedScale === '125' || savedScale === '150') {
				scale = savedScale;
			}
		} catch {
			// ignore
		}
		user = await fetchCurrentUser();
		await refreshStorage();
	});
</script>

<svelte:head>
	<title>Settings — Swara Studio</title>
</svelte:head>

<main class="container">
	<header>
		<h1>Settings</h1>
		<p class="lead">Manage offline audio storage, appearance, accessibility, and your account.</p>
	</header>

	{#if statusText}
		<p class="notice" role="status">{statusText}</p>
	{/if}

	<section class="panel" aria-labelledby="storage-heading">
		<h2 id="storage-heading">Offline Audio &amp; Browser Cache</h2>
		{#if storage}
			<p class="muted">
				Currently using <strong>{formatBytes(storage.usageBytes)}</strong> of {formatBytes(storage.quotaBytes)} available browser storage.
			</p>
		{:else}
			<p class="muted">Storage quota reporting is unavailable in this browser.</p>
		{/if}

		{#if cachedPacks.length > 0}
			<ul class="cache-list">
				{#each cachedPacks as p (p.id)}
					<li>
						<div>
							<strong>{SAMPLE_PACK_CATALOG[p.id]?.name ?? p.id}</strong>
							<small>{p.cachedFiles} files cached</small>
						</div>
						<button type="button" class="btn" disabled={busy} onclick={() => void handleRemovePack(p)}>
							Remove
						</button>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="muted">
				No downloaded instrument packs stored yet. Visit the
				<a href={`${base}/downloads/`}>Download Center</a> to save piano or sitar recordings locally.
			</p>
		{/if}

		<div class="actions">
			<button type="button" class="btn btn-secondary" disabled={busy} onclick={() => void handleClearAudioCache()}>
				Clear Audio Cache
			</button>
			<button type="button" class="btn" disabled={busy} onclick={() => void handleClearAllCaches()}>
				Clear All App &amp; Audio Cache
			</button>
			<a class="btn btn-ghost" href={`${base}/downloads/`}>Open Download Center</a>
		</div>
	</section>

	<section class="panel" aria-labelledby="appearance-heading">
		<h2 id="appearance-heading">Appearance &amp; Accessibility</h2>
		<div class="form-row">
			<label class="field">
				<span>Theme</span>
				<select bind:value={theme} onchange={applyAppearance}>
					<option value="dark">Dark Studio</option>
					<option value="high-contrast">High Contrast</option>
					<option value="light">Soft Light</option>
				</select>
			</label>
			<label class="field">
				<span>Text Size</span>
				<select bind:value={scale} onchange={applyAppearance}>
					<option value="100">100%</option>
					<option value="125">125%</option>
					<option value="150">150%</option>
				</select>
			</label>
		</div>
	</section>

	<section class="panel" aria-labelledby="account-heading">
		<h2 id="account-heading">Account &amp; Session</h2>
		{#if user}
			<p class="muted">
				Signed in as <strong>{user.display_name}</strong> (<code>{user.username}</code>) • Role: {user.role}
			</p>
			<div class="actions">
				<button type="button" class="btn btn-primary" disabled={busy} onclick={() => void handleLogout()}>
					Sign Out
				</button>
			</div>
		{:else}
			<p class="muted">Not currently signed in.</p>
			<a class="btn btn-primary" href={`${base}/login/`}>Sign In</a>
		{/if}
	</section>
</main>

<style>
	.container {
		max-width: 820px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.5rem;
	}
	h1 {
		margin: 0 0 0.35rem;
	}
	.lead {
		margin: 0;
		color: var(--text-muted);
	}
	.notice {
		padding: 0.75rem 1rem;
		border-radius: 10px;
		background: var(--bg-panel);
		border: 1px solid var(--accent);
		margin: 0;
	}
	.panel {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.35rem 1.5rem;
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
	}
	.panel h2 {
		margin: 0;
		font-size: 1.2rem;
	}
	.muted {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.5;
	}
	.cache-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
	}
	.cache-list li {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 1rem;
		padding: 0.75rem 0.9rem;
		border-radius: 10px;
		background: var(--bg-input);
		border: 1px solid var(--border);
	}
	.cache-list small {
		display: block;
		color: var(--text-muted);
	}
	.form-row {
		display: flex;
		flex-wrap: wrap;
		gap: 1rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
		min-width: 190px;
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}
</style>
