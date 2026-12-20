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
	let suggestions = $state<LyricTrack[]>([]);
	let showSuggestions = $state(false);
	let selected = $state<LyricTrack | null>(null);
	let viewMode = $state<'plain' | 'synced'>('plain');
	let syncedOnly = $state(false);
	let lyricFilter = $state('');
	let debounceTimer: ReturnType<typeof setTimeout> | undefined;
	let suggestReqId = 0;

	const QUICK_SEARCHES = ['Tum Hi Ho', 'Kesariya', 'Coldplay Yellow', 'Blinding Lights', 'Perfect Ed Sheeran'];

	function formatDuration(sec?: number): string {
		if (!sec || sec <= 0) return '';
		const m = Math.floor(sec / 60);
		const s = Math.floor(sec % 60);
		return `${m}:${String(s).padStart(2, '0')}`;
	}

	const filteredResults = $derived(
		syncedOnly ? results.filter((t) => Boolean(t.syncedLyrics)) : results
	);

	const activeText = $derived(
		selected
			? viewMode === 'synced' && selected.syncedLyrics
				? selected.syncedLyrics
				: selected.plainLyrics || selected.syncedLyrics || ''
			: ''
	);

	const displayedLines = $derived.by(() => {
		const lines = activeText.split('\n');
		const needle = lyricFilter.trim().toLowerCase();
		if (!needle) return lines;
		return lines.filter((line) => line.toLowerCase().includes(needle));
	});

	const wordCount = $derived(
		activeText
			.replace(/\[\d{1,2}:\d{2}(?:\.\d{1,3})?\]/g, '')
			.trim()
			.split(/\s+/)
			.filter(Boolean).length
	);

	let searchId = 0;
	let activeSuggestion = $state(-1);
	function dismissSuggestions() {
		clearTimeout(debounceTimer);
		suggestReqId++;
		activeSuggestion = -1;
		showSuggestions = false;
	}
	function suggestionKey(e: KeyboardEvent) {
		if (e.key === 'Escape' && showSuggestions) {
			e.preventDefault();
			dismissSuggestions();
		} else if (e.key === 'Tab') dismissSuggestions();
		else if (suggestions.length && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
			e.preventDefault();
			showSuggestions = true;
			const count = suggestions.length;
			activeSuggestion = e.key === 'ArrowDown' ? (activeSuggestion + 1) % count :
				activeSuggestion <= 0 ? count - 1 : activeSuggestion - 1;
			requestAnimationFrame(() => document.getElementById(`lyric-option-${activeSuggestion}`)?.scrollIntoView({block: 'nearest'}));
		} else if (showSuggestions && activeSuggestion >= 0 && e.key === 'Enter') {
			e.preventDefault();
			selectSuggestion(suggestions[activeSuggestion]);
		}
	}
	function onQueryInput(value: string) {
		dismissSuggestions();
		searchId++;
		loading = false;
		suggestions = [];
		const q = value.trim();
		if (q.length < 3) return;
		const reqId = suggestReqId;
		debounceTimer = setTimeout(async () => {
			try {
				const res = await fetch(`https://lrclib.net/api/search?q=${encodeURIComponent(q)}`);
				if (!res.ok || reqId !== suggestReqId) return;
				const data = (await res.json()) as LyricTrack[];
				if (reqId !== suggestReqId) return;
				suggestions = (Array.isArray(data) ? data : [])
					.filter((t) => Boolean(t.syncedLyrics || (!syncedOnly && t.plainLyrics)))
					.slice(0, 6);
				showSuggestions = suggestions.length > 0;
			} catch {
				if (reqId === suggestReqId) {
					suggestions = [];
					showSuggestions = false;
				}
			}
		}, 300);
	}

	async function runSearch(searchTerm: string) {
		const q = searchTerm.trim();
		if (q.length < 2) return;
		query = q;
		const id = ++searchId;
		dismissSuggestions();
		suggestions = [];
		loading = true;
		errorText = '';
		statusText = '';
		lyricFilter = '';
		results = [];
		selected = null;
		try {
			const res = await fetch(`https://lrclib.net/api/search?q=${encodeURIComponent(q)}`);
			if (!res.ok) throw new Error(`Lyrics API returned HTTP ${res.status}`);
			const data = (await res.json()) as LyricTrack[];
			const usable = Array.isArray(data)
				? data.filter((t) => Boolean(t.syncedLyrics || t.plainLyrics))
				: [];
			if (id !== searchId) return;
			results = usable;
			if (usable.length > 0) {
				selected = filteredResults[0] ?? null;
				viewMode = !syncedOnly && selected?.plainLyrics ? 'plain' : 'synced';
				statusText = `Found ${filteredResults.length} matching tracks.`;
			} else {
				statusText = 'No lyrics found for that search. Try adding the artist name.';
			}
		} catch (err) {
			if (id !== searchId) return;
			errorText = err instanceof Error ? err.message : 'Unable to reach the lyrics service.';
		} finally {
			if (id === searchId) loading = false;
		}
	}

	function selectSuggestion(track: LyricTrack) {
		dismissSuggestions();
		searchId++;
		loading = false;
		errorText = '';
		query = `${track.trackName} ${track.artistName}`;
		results = [track, ...suggestions.filter((s) => s.id !== track.id)];
		selected = track;
		viewMode = !syncedOnly && track.plainLyrics ? 'plain' : 'synced';
		lyricFilter = '';
		statusText = `Loaded "${track.trackName}" by ${track.artistName}.`;
	}

	async function searchLyrics(e: SubmitEvent) {
		e.preventDefault();
		await runSearch(query);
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
			Search plain and time-synced (<code>.lrc</code>) song lyrics with instant suggestions, line
			filtering, copy, and download — powered by <strong>LRCLIB</strong>.
		</p>
	</header>

	<form class="search-wrap" onsubmit={searchLyrics}>
		<div class="search-bar">
			<label for="lyrics-q" class="sr-only">Search song title or artist</label>
			<input
				id="lyrics-q"
				type="search"
				required
				minlength="2"
				bind:value={query}
				role="combobox"
				aria-autocomplete="list"
				aria-expanded={showSuggestions}
				aria-controls="lyric-options"
				aria-activedescendant={showSuggestions && activeSuggestion >= 0 ? `lyric-option-${activeSuggestion}` : undefined}
				onkeydown={suggestionKey}
				onblur={() => dismissSuggestions()}
				oninput={(e) => onQueryInput(e.currentTarget.value)}
				onfocus={() => { if (suggestions.length > 0) showSuggestions = true; }}
				placeholder="Search song title or artist (e.g., Tum Hi Ho, Coldplay Yellow)..."
				autocomplete="off"
			/>
			<button type="submit" class="btn btn-primary" disabled={loading}>
				{loading ? 'Searching...' : 'Search Lyrics'}
			</button>
		</div>

		<ul id="lyric-options" hidden={!showSuggestions} class="suggestions" role="listbox" aria-label="Search suggestions">
			{#each suggestions as s, i (s.id)}
				<li role="option" aria-selected={activeSuggestion === i} id={`lyric-option-${i}`}
					tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={() => selectSuggestion(s)} onkeydown={suggestionKey}>
					<span><strong>{s.trackName}</strong> — {s.artistName}</span>
					{#if s.syncedLyrics}<span class="pill">LRC</span>{/if}
				</li>
			{/each}
		</ul>
	</form>

	<div class="quick-chips" aria-label="Quick search examples">
		<span class="chip-label">Try:</span>
		{#each QUICK_SEARCHES as sample (sample)}
			<button type="button" class="chip" onclick={() => void runSearch(sample)}>{sample}</button>
		{/each}
	</div>

	{#if statusText}<p class="msg ok" role="status">{statusText}</p>{/if}
	{#if errorText}<p class="msg err" role="alert">{errorText}</p>{/if}

	{#if results.length > 0}
		<div class="results-toolbar">
			<label class="toggle-synced">
				<input
					type="checkbox"
					bind:checked={syncedOnly}
					onchange={(event) => {
						dismissSuggestions();
						suggestions = [];
						const only = event.currentTarget.checked;
						if (only && !selected?.syncedLyrics) selected = results.find(t => t.syncedLyrics) ?? null;
						if (!only && !selected) selected = results[0] ?? null;
						viewMode = only || !selected?.plainLyrics ? 'synced' : 'plain';
					}}
				/>
				<span>Synced LRC only ({results.filter((t) => Boolean(t.syncedLyrics)).length})</span>
			</label>
			<small class="muted">Showing {filteredResults.length} of {results.length} results</small>
		</div>

		<div class="lyrics-grid">
			<section class="results-col" aria-label="Search results">
				{#each filteredResults as t (t.id)}
					<button
						type="button"
						class="result-row"
						class:active={selected?.id === t.id}
						aria-pressed={selected?.id === t.id}
						onclick={() => {
							selected = t;
							viewMode = !syncedOnly && t.plainLyrics ? 'plain' : 'synced';
							lyricFilter = '';
						}}
					>
						<strong>{t.trackName}</strong>
						<small>{t.artistName}{t.albumName ? ` • ${t.albumName}` : ''}</small>
						<div class="meta-row">
							{#if t.duration}<small>{formatDuration(t.duration)}</small>{/if}
							{#if t.syncedLyrics}<span class="pill">Synced LRC</span>{/if}
						</div>
					</button>
				{:else}
					<p class="muted">No synced tracks in this result set. Uncheck "Synced LRC only" to view all.</p>
				{/each}
			</section>

			<section class="viewer-col" aria-label="Selected lyrics">
				{#if selected}
					<div class="viewer-head">
						<div>
							<h2>{selected.trackName}</h2>
							<p class="muted">
								{selected.artistName}
								{#if selected.duration} • {formatDuration(selected.duration)}{/if}
								• {wordCount} words
							</p>
						</div>
						<div class="viewer-actions">
							{#if !syncedOnly && selected.plainLyrics && selected.syncedLyrics}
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

					<input
						type="search"
						class="lyric-filter"
						bind:value={lyricFilter}
						placeholder="Filter lines inside these lyrics..."
						aria-label="Filter lines inside lyrics"
					/>

					<pre class="lyrics-body">{displayedLines.join('\n') || 'No lines match your filter.'}</pre>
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
		gap: 1.1rem;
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
	.search-wrap {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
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
	.suggestions[hidden] { display: none; }
	.suggestions {
		list-style: none;
		margin: 0;
		padding: 0.3rem;
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: 12px;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}
	.suggestions li {
		width: 100%;
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 0.75rem;
		text-align: left;
		padding: 0.55rem 0.75rem;
		border: 0;
		border-radius: 8px;
		background: transparent;
		color: var(--text);
		cursor: pointer;
	}
	.suggestions li[aria-selected="true"], .suggestions li:hover {
		background: var(--bg-input);
	}
	.quick-chips {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.45rem;
	}
	.chip-label {
		font-size: 0.85rem;
		color: var(--text-muted);
	}
	.chip {
		padding: 0.3rem 0.7rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--text);
		font-size: 0.84rem;
		cursor: pointer;
	}
	.chip:hover {
		border-color: var(--accent);
	}
	.results-toolbar {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 0.75rem;
	}
	.toggle-synced {
		display: inline-flex;
		align-items: center;
		gap: 0.45rem;
		cursor: pointer;
		font-size: 0.9rem;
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
		gap: 0.85rem;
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
	.lyric-filter {
		width: 100%;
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
