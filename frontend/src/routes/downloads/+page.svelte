<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import {
		SAMPLE_PACK_CATALOG,
		fetchAvailableBanks,
		getPackCacheStatus,
		downloadPackToBrowser,
		removePackFromCache,
		clearAllSampleCaches,
		getStorageEstimate,
		formatBytes,
		type PackCacheStatus
	} from '$lib/sampleCache';

	let loading = $state(true);
	let errorText = $state('');
	let statusText = $state('');
	let statuses = $state<Record<string, PackCacheStatus>>({});
	let storage = $state<{ usageBytes: number; quotaBytes: number } | null>(null);
	let busyPack = $state<string | null>(null);
	let progressMap = $state<Record<string, { done: number; total: number; file: string }>>({});

	async function refreshAll() {
		loading = true;
		errorText = '';
		try {
			const banks = await fetchAvailableBanks();
			const next: Record<string, PackCacheStatus> = {};
			for (const b of banks) {
				if (!b.available) {
					next[b.id] = {
						id: b.id,
						available: false,
						manifestUrl: b.manifest,
						cached: false,
						cachedFiles: 0,
						totalFiles: 0
					};
					continue;
				}
				next[b.id] = await getPackCacheStatus(b.id, b.manifest);
			}
			// Check open-source external CDN packs (zero server hosting)
			const cache = typeof caches !== 'undefined' ? await caches.open('swara-samples-v1') : null;
			for (const pack of Object.values(SAMPLE_PACK_CATALOG)) {
				if (pack.externalCdn && pack.cdnManifestUrl) {
					const hit = cache ? await cache.match(pack.cdnManifestUrl) : undefined;
					next[pack.id] = {
						id: pack.id,
						available: true,
						manifestUrl: pack.cdnManifestUrl,
						cached: Boolean(hit),
						cachedFiles: hit ? 1 : 0,
						totalFiles: 1
					};
				}
			}
			statuses = next;
			storage = await getStorageEstimate();
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'Unable to load sample packs.';
		} finally {
			loading = false;
		}
	}

	async function handleDownload(id: string) {
		const st = statuses[id];
		const pack = SAMPLE_PACK_CATALOG[id];
		if (!st || !st.available) return;
		busyPack = id;
		errorText = '';
		statusText = `Downloading ${pack?.name ?? id} into browser storage...`;
		try {
			if (pack?.externalCdn && pack.cdnManifestUrl) {
				const cache = await caches.open('swara-samples-v1');
				progressMap = { ...progressMap, [id]: { done: 0, total: 1, file: pack.id } };
				const res = await fetch(pack.cdnManifestUrl);
				if (!res.ok) throw new Error(`CDN returned HTTP ${res.status}`);
				await cache.put(pack.cdnManifestUrl, res);
				progressMap = { ...progressMap, [id]: { done: 1, total: 1, file: pack.id } };
				statusText = `Saved ${pack.name} from open CDN into browser storage.`;
			} else {
				const result = await downloadPackToBrowser(id, st.manifestUrl, (done, total, file) => {
					progressMap = { ...progressMap, [id]: { done, total, file } };
				});
				statusText = `Saved ${result.totalFiles} files for ${pack?.name ?? id} in browser storage.`;
			}
			await refreshAll();
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'Download failed.';
			statusText = '';
		} finally {
			busyPack = null;
			const copy = { ...progressMap };
			delete copy[id];
			progressMap = copy;
		}
	}

	async function handleRemove(id: string) {
		const st = statuses[id];
		if (!st) return;
		busyPack = id;
		errorText = '';
		try {
			const count = await removePackFromCache(id, st.manifestUrl);
			statusText = `Removed ${count} cached files for ${SAMPLE_PACK_CATALOG[id]?.name ?? id}.`;
			await refreshAll();
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'Failed to remove pack.';
		} finally {
			busyPack = null;
		}
	}

	async function handleClearAll() {
		busyPack = '__all__';
		errorText = '';
		try {
			const count = await clearAllSampleCaches();
			statusText = `Cleared ${count} cached audio files from browser storage.`;
			await refreshAll();
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'Failed to clear cache.';
		} finally {
			busyPack = null;
		}
	}

	onMount(() => {
		void refreshAll();
	});
</script>

<svelte:head>
	<title>Download Center — Swara Studio</title>
</svelte:head>

<main class="container">
	<header class="page-head">
		<div>
			<span class="eyebrow">Offline Audio Library</span>
			<h1>Download Center</h1>
			<p class="lead">
				Download open-source, studio-recorded instrument banks directly into your browser storage for
				faster, offline-ready playback. Manage or clear cached audio anytime here or in
				<a href={`${base}/settings/`}>Settings</a>.
			</p>
		</div>
		<div class="storage-card" aria-live="polite">
			<strong>Browser Storage</strong>
			{#if storage}
				<p>{formatBytes(storage.usageBytes)} used of {formatBytes(storage.quotaBytes)}</p>
			{:else}
				<p>Storage usage unavailable in this browser.</p>
			{/if}
			<button
				type="button"
				class="btn btn-secondary"
				disabled={busyPack !== null}
				onclick={() => void handleClearAll()}
			>
				{busyPack === '__all__' ? 'Clearing...' : 'Clear Audio Cache'}
			</button>
		</div>
	</header>

	{#if statusText}
		<p class="notice ok" role="status">{statusText}</p>
	{/if}
	{#if errorText}
		<p class="notice err" role="alert">{errorText}</p>
	{/if}

	{#if loading}
		<p class="muted" role="status">Checking available instrument packs...</p>
	{:else}
		<section class="pack-grid" aria-label="Available sample packs">
			{#each Object.values(SAMPLE_PACK_CATALOG) as pack (pack.id)}
				{@const st = statuses[pack.id]}
				{@const prog = progressMap[pack.id]}
				<article class="pack-card">
					<div class="pack-top">
						<span class="badge">{pack.quality}</span>
						<span class="size">{pack.estimatedSize}</span>
					</div>
					<h2>{pack.name}</h2>
					<p class="subtitle">{pack.subtitle}</p>
					<p class="desc">{pack.description}</p>
					<p class="meta">
						<strong>License:</strong> {pack.license} •
						<a href={pack.sourceUrl} target="_blank" rel="noopener noreferrer">Source</a>
					</p>

					{#if prog}
						<div class="progress-wrap" aria-live="polite">
							<div class="progress-bar">
								<div
									class="progress-fill"
									style={`width: ${prog.total ? Math.round((prog.done / prog.total) * 100) : 0}%`}
								></div>
							</div>
							<small>{prog.done} / {prog.total} files ({prog.file})</small>
						</div>
					{/if}

					<div class="pack-actions">
						{#if !st?.available}
							<span class="muted">Currently unavailable on server</span>
						{:else if st.cached}
							<span class="cached-pill">Saved Offline ({st.cachedFiles} files)</span>
							<button
								type="button"
								class="btn"
								disabled={busyPack !== null}
								onclick={() => void handleRemove(pack.id)}
							>
								Remove
							</button>
						{:else}
							<button
								type="button"
								class="btn btn-primary"
								disabled={busyPack !== null}
								onclick={() => void handleDownload(pack.id)}
							>
								{busyPack === pack.id ? 'Downloading...' : 'Save to Browser Storage'}
							</button>
						{/if}
					</div>
				</article>
			{/each}
		</section>
	{/if}
</main>

<style>
	.container {
		max-width: 1120px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.5rem;
	}
	.page-head {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 1.5rem;
		align-items: flex-start;
	}
	.eyebrow {
		font-size: 0.78rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--accent);
	}
	h1 {
		margin: 0.2rem 0 0.5rem;
		font-size: clamp(1.8rem, 3vw, 2.3rem);
	}
	.lead {
		max-width: 60ch;
		margin: 0;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.storage-card {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1rem 1.2rem;
		min-width: 240px;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}
	.storage-card p {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.92rem;
	}
	.notice {
		padding: 0.8rem 1rem;
		border-radius: 10px;
		margin: 0;
	}
	.notice.ok {
		background: var(--bg-panel);
		border: 1px solid var(--accent);
	}
	.notice.err {
		background: var(--bg-panel);
		border: 1px solid #ef4444;
		color: #fca5a5;
	}
	.pack-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
		gap: 1.25rem;
	}
	.pack-card {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.35rem;
		display: flex;
		flex-direction: column;
		gap: 0.65rem;
	}
	.pack-top {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 0.5rem;
	}
	.badge {
		font-size: 0.75rem;
		padding: 0.2rem 0.6rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--secondary);
		font-weight: 600;
	}
	.size {
		font-size: 0.85rem;
		color: var(--text-muted);
		font-weight: 600;
	}
	.pack-card h2 {
		margin: 0;
		font-size: 1.25rem;
	}
	.subtitle {
		margin: 0;
		color: var(--accent);
		font-size: 0.92rem;
		font-weight: 600;
	}
	.desc,
	.meta {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.5;
		font-size: 0.92rem;
	}
	.progress-wrap {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
	}
	.progress-bar {
		height: 8px;
		border-radius: 999px;
		background: var(--bg-input);
		overflow: hidden;
	}
	.progress-fill {
		height: 100%;
		background: var(--accent);
		transition: width 0.2s ease;
	}
	.pack-actions {
		margin-top: auto;
		padding-top: 0.5rem;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.75rem;
	}
	.cached-pill {
		font-size: 0.85rem;
		font-weight: 600;
		color: #4ade80;
	}
	.muted {
		color: var(--text-muted);
	}
</style>
