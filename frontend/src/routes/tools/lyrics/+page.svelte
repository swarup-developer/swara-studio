<script lang="ts">
	import { base } from '$app/paths';

	interface LyricTrack {
		id: number;
		trackName: string;
		artistName: string;
		albumName?: string;
		duration?: number;
		plainLyrics?: string | null;
		syncedLyrics?: string | null;
	}

	let query = $state('');
	let loading = $state(false);
	let errorText = $state('');
	let statusText = $state('');
	let results = $state<LyricTrack[]>([]);
	let selected = $state<LyricTrack | null>(null);
	let viewMode = $state<'plain' | 'synced'>('plain');

	function formatDuration(sec?: number): string {
		if (!sec || sec <= 0) return '';
		const m = Math.floor(sec / 60);
		const s = Math.floor(sec % 60);
		return `${m}:${String(s).padStart(2, '0')}`;
	}

	const activeText = $derived(
		selected
			? viewMode === 'synced' && selected.syncedLyrics
				? selected.syncedLyrics
				: selected.plainLyrics || selected.syncedLyrics || ''
			: ''
	);

	async function searchLyrics(e: SubmitEvent) {
		e.preventDefault();
		const q = query.trim();
		if (q.length < 2) return;
		loading = true;
		errorText = '';
		statusText = '';
		results = [];
		selected = null;
		try {
			const res = await fetch(`https://lrclib.net/api/search?q=${encodeURIComponent(q)}`);
			if (!res.ok) throw new Error(`Lyrics API returned HTTP ${res.status}`);
			const data = (await res.json()) as LyricTrack[];
			const usable = Array.isArray(data)
				? data.filter((t) => Boolean(t.plainLyrics || t.syncedLyrics))
				: [];
			results = usable;
			if (usable.length > 0) {
				selected = usable[0];
				viewMode = usable[0].plainLyrics ? 'plain' : 'synced';
				statusText = `Found ${usable.length} matching tracks.`;
			} else {
				statusText = 'No lyrics found for that search. Try adding the artist name.';
			}
		} catch (err) {
			errorText = err instanceof Error ? err.message : 'Unable to reach the lyrics service.';
		} finally {
			loading = false;
		}
	}

	async function copyLyrics() {
		if (!activeText) return;
		try {
			await navigator.clipboard.writeText(activeText);
			statusText = 'Lyrics copied to clipboard.';
		} catch {
			errorText = 'Could not copy automatically. Please select and copy the text.';
		}
	}

	function downloadLyrics() {
		if (!selected || !activeText) return;
		const ext = viewMode === 'synced' && selected.syncedLyrics ? 'lrc' : 'txt';
		const filename = `${selected.artistName} - ${selected.trackName}.${ext}`.replace(/[\\/:*?"<>|]/g, '_');
		const blob = new Blob([activeText], { type: 'text/plain;charset=utf-8' });
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = filename;
		a.click();
		URL.revokeObjectURL(url);
		statusText = `Downloaded ${filename}`;
	}
</script>

<svelte:head>
	<title>Lyrics Finder — Swara Studio Tools</title>
</svelte:head>

<main class="lyrics-wrap">
	<header class="head">
		<a class="back-link" href={`${base}/tools/`}>← Back to Tools</a>
		<h1>Lyrics Finder</h1>
		<p class="lead">
			Search plain and time-synced (<code>.lrc</code>) song lyrics powered by the free open
			<strong>LRCLIB</strong> catalog.
		</p>
	</header>

	<form class="search-bar" onsubmit={searchLyrics}>
		<label for="lyrics-q" class="sr-only">Search song title or artist</label>
		<input
			id="lyrics-q"
			type="search"
			required
			minlength="2"
			bind:value={query}
			placeholder="Search song title or artist (e.g., Tum Hi Ho, Coldplay Yellow)..."
		/>
		<button type="submit" class="btn btn-primary" disabled={loading}>
			{loading ? 'Searching...' : 'Search Lyrics'}
		</button>
	</form>

	{#if statusText}<p class="msg ok" role="status">{statusText}</p>{/if}
	{#if errorText}<p class="msg err" role="alert">{errorText}</p>{/if}

	{#if results.length > 0}
		<div class="lyrics-grid">
			<section class="results-col" aria-label="Search results">
				{#each results as t (t.id)}
					<button
						type="button"
						class="result-row"
						class:active={selected?.id === t.id}
						onclick={() => {
							selected = t;
							viewMode = t.plainLyrics ? 'plain' : 'synced';
						}}
					>
						<strong>{t.trackName}</strong>
						<small>{t.artistName}{t.albumName ? ` • ${t.albumName}` : ''}</small>
						<div class="meta-row">
							{#if t.duration}<small>{formatDuration(t.duration)}</small>{/if}
							{#if t.syncedLyrics}<span class="pill">Synced LRC</span>{/if}
						</div>
					</button>
				{/each}
			</section>

			<section class="viewer-col" aria-label="Selected lyrics">
				{#if selected}
					<div class="viewer-head">
						<div>
							<h2>{selected.trackName}</h2>
							<p class="muted">{selected.artistName}</p>
						</div>
						<div class="viewer-actions">
							{#if selected.plainLyrics && selected.syncedLyrics}
								<button
									type="button"
									class="btn"
									onclick={() => (viewMode = viewMode === 'plain' ? 'synced' : 'plain')}
								>
									{viewMode === 'plain' ? 'Show Synced LRC' : 'Show Plain'}
								</button>
							{/if}
							<button type="button" class="btn" onclick={() => void copyLyrics()}>Copy</button>
							<button type="button" class="btn btn-primary" onclick={downloadLyrics}>
								Download .{viewMode === 'synced' && selected.syncedLyrics ? 'lrc' : 'txt'}
							</button>
						</div>
					</div>
					<pre class="lyrics-body">{activeText}</pre>
				{/if}
			</section>
		</div>
	{/if}
</main>

<style>
	.lyrics-wrap {
		max-width: 1180px;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.25rem;
	}
	.back-link {
		color: var(--accent);
		text-decoration: none;
		font-weight: 600;
		font-size: 0.9rem;
	}
	h1 {
		margin: 0.25rem 0 0.35rem;
	}
	.lead {
		margin: 0;
		color: var(--text-muted);
	}
	.search-bar {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}
	.search-bar input {
		flex: 1;
		min-width: 240px;
	}
	.msg {
		margin: 0;
		padding: 0.7rem 0.95rem;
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
	.lyrics-grid {
		display: grid;
		grid-template-columns: minmax(260px, 1fr) minmax(320px, 1.8fr);
		gap: 1.25rem;
	}
	@media (max-width: 820px) {
		.lyrics-grid {
			grid-template-columns: 1fr;
		}
	}
	.results-col {
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
		max-height: 620px;
		overflow-y: auto;
	}
	.result-row {
		text-align: left;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		padding: 0.85rem;
		border-radius: 12px;
		border: 1px solid var(--border);
		background: var(--bg-panel);
		color: var(--text);
		cursor: pointer;
	}
	.result-row.active {
		border-color: var(--accent);
	}
	.result-row small {
		color: var(--text-muted);
	}
	.meta-row {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		margin-top: 0.2rem;
	}
	.pill {
		font-size: 0.7rem;
		padding: 0.12rem 0.5rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--accent);
		font-weight: 700;
	}
	.viewer-col {
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.35rem;
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}
	.viewer-head {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: flex-start;
		gap: 0.75rem;
		padding-bottom: 0.75rem;
		border-bottom: 1px solid var(--border);
	}
	.viewer-head h2 {
		margin: 0;
		font-size: 1.3rem;
	}
	.viewer-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.lyrics-body {
		margin: 0;
		white-space: pre-wrap;
		font-family: inherit;
		line-height: 1.7;
		max-height: 540px;
		overflow-y: auto;
	}
	.muted {
		margin: 0.15rem 0 0;
		color: var(--text-muted);
	}
</style>
