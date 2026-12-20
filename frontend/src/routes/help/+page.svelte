<script lang="ts">
	import { base } from '$app/paths';

	interface HelpArticle {
		slug: string;
		category: string;
		title: string;
		summary: string;
		body: string;
		author: string;
		updated_at: string;
	}

	let articles = $state<HelpArticle[]>([]);
	let search = $state('');
	let category = $state('All');
	let loading = $state(true);

	const categories = $derived(['All', ...new Set(articles.map((a) => a.category))]);

	const categoryCounts = $derived.by(() => {
		const map = new Map<string, number>();
		for (const a of articles) {
			map.set(a.category, (map.get(a.category) ?? 0) + 1);
		}
		return [...map.entries()];
	});

	const filtered = $derived(
		articles.filter((a) => {
			const matchCat = category === 'All' || a.category === category;
			const q = search.trim().toLowerCase();
			const matchQ =
				!q ||
				a.title.toLowerCase().includes(q) ||
				a.summary.toLowerCase().includes(q) ||
				a.author.toLowerCase().includes(q) ||
				a.category.toLowerCase().includes(q);
			return matchCat && matchQ;
		})
	);

	async function loadArticles() {
		loading = true;
		try {
			const res = await fetch(`${base}/api/help`);
			if (res.ok) {
				const data = (await res.json()) as HelpArticle[];
				if (Array.isArray(data)) articles = data;
			}
		} catch {
			// leave empty state message
		} finally {
			loading = false;
		}
	}

	let started = false;
	$effect(() => {
		if (started) return;
		started = true;
		void loadArticles();
	});
</script>

<svelte:head>
	<title>Help Center — Swara Studio</title>
</svelte:head>

<main class="hc-wrap">
	<!-- Google / YouTube Help Center style centered hero -->
	<section class="hc-hero" aria-labelledby="hc-title">
		<div class="hc-icon" aria-hidden="true">♪</div>
		<h1 id="hc-title">How can we help you?</h1>
		<label class="hc-search">
			<span class="sr-only">Search Help Center</span>
			<input
				type="search"
				placeholder="Describe your issue or search articles…"
				bind:value={search}
			/>
		</label>
	</section>

	<!-- Browse by Topic cards -->
	{#if !search.trim() && categoryCounts.length > 0}
		<section class="hc-section" aria-labelledby="topics-title">
			<h2 id="topics-title">Browse by topic</h2>
			<div class="topics-grid">
				{#each categoryCounts as [cat, count] (cat)}
					<button
						type="button"
						class={['topic-card', category === cat && 'active']}
						onclick={() => (category = category === cat ? 'All' : cat)}
					>
						<strong>{cat}</strong>
						<span>{count} {count === 1 ? 'article' : 'articles'}</span>
					</button>
				{/each}
			</div>
		</section>
	{/if}

	<!-- Articles list — each opens on its own separate page -->
	<section class="hc-section" aria-labelledby="articles-title">
		<div class="section-row">
			<h2 id="articles-title">
				{category === 'All' ? 'Popular help articles' : `${category} articles`}
			</h2>
			<div class="filter-pills" role="group" aria-label="Filter category">
				{#each categories as cat (cat)}
					<button
						type="button"
						class={['btn', 'btn-tiny', category === cat && 'btn-primary']}
						onclick={() => (category = cat)}
					>
						{cat}
					</button>
				{/each}
			</div>
		</div>

		{#if loading}
			<p class="muted">Loading Help Center articles…</p>
		{:else if filtered.length === 0}
			<p class="muted">No articles match your search. Try another keyword or <a href={`${base}/contact/`}>contact us</a>.</p>
		{:else}
			<ul class="articles-list">
				{#each filtered as art (art.slug)}
					<li>
						<a class="article-row" href={`${base}/help/article/?slug=${encodeURIComponent(art.slug)}`}>
							
							<span class="row-copy">
								<span class="row-title">{art.title}</span>
								<span class="row-summary">{art.summary}</span>
								<span class="row-meta">
									{art.category} • Written by <strong>{art.author}</strong> • Updated {art.updated_at}
								</span>
							</span>
							<span class="row-arrow" aria-hidden="true">›</span>
						</a>
					</li>
				{/each}
			</ul>
		{/if}
	</section>

	<section class="hc-bottom">
		<div>
			<h2>Need more help?</h2>
			<p class="muted">Can’t find the answer you’re looking for? Reach out to our team.</p>
		</div>
		<div class="bottom-actions">
			<a class="btn btn-primary link-btn" href={`${base}/contact/`}>Contact Us</a>
			<a class="btn btn-ghost link-btn" href={`${base}/admin/`}>Manage Articles</a>
		</div>
	</section>
</main>

<style>
	.hc-wrap {
		max-width: 1020px;
		width: 100%;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 2.25rem;
	}
	.hc-hero {
		text-align: center;
		padding: 2.25rem 1.5rem;
		border-radius: 20px;
		background:
			radial-gradient(circle at 50% 0%, rgba(242, 183, 73, 0.16), transparent 60%),
			var(--bg-elev);
		border: 1px solid var(--border);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 1rem;
	}
	.hc-icon {
		width: 52px;
		height: 52px;
		border-radius: 14px;
		background: var(--accent);
		color: var(--accent-ink);
		display: grid;
		place-items: center;
		font-size: 1.6rem;
		font-weight: 800;
	}
	.hc-hero h1 {
		margin: 0;
		font-size: clamp(1.7rem, 3.5vw, 2.35rem);
		letter-spacing: -0.02em;
	}
	.hc-search {
		width: 100%;
		max-width: 620px;
	}
	.hc-search input {
		width: 100%;
		min-height: 52px;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--text);
		padding: 0.65rem 1.35rem;
		font: inherit;
		font-size: 1rem;
		box-shadow: 0 6px 20px rgba(0, 0, 0, 0.25);
	}
	.hc-section h2 {
		margin: 0 0 1rem;
		font-size: 1.25rem;
	}
	.topics-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
		gap: 0.75rem;
	}
	.topic-card {
		background: var(--bg-elev);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1.1rem;
		text-align: left;
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		cursor: pointer;
		font: inherit;
	}
	.topic-card:hover,
	.topic-card.active {
		border-color: var(--accent);
	}
	.topic-card span {
		font-size: 0.82rem;
		color: var(--text-muted);
	}
	.section-row {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 0.75rem;
		margin-bottom: 1rem;
	}
	.section-row h2 {
		margin: 0;
	}
	.filter-pills {
		display: flex;
		flex-wrap: wrap;
		gap: 0.35rem;
	}
	.articles-list {
		list-style: none;
		margin: 0;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: 16px;
		overflow: hidden;
		background: var(--bg-elev);
	}
	.articles-list li + li {
		border-top: 1px solid var(--border);
	}
	.article-row {
		display: grid;
		grid-template-columns: auto 1fr auto;
		gap: 0.9rem;
		align-items: center;
		padding: 1.1rem 1.25rem;
		color: var(--text);
		text-decoration: none;
	}
	.article-row:hover {
		background: var(--bg-input);
	}
	.doc-glyph {
		font-size: 1.25rem;
	}
	.row-copy {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		min-width: 0;
	}
	.row-title {
		font-weight: 700;
		font-size: 1.02rem;
		color: var(--accent);
	}
	.row-summary {
		font-size: 0.9rem;
		color: var(--text-muted);
	}
	.row-meta {
		font-size: 0.78rem;
		color: var(--text-muted);
	}
	.row-arrow {
		font-size: 1.5rem;
		color: var(--text-muted);
	}
	.hc-bottom {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.5rem;
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 1rem;
	}
	.hc-bottom h2 {
		margin: 0 0 0.25rem;
		font-size: 1.15rem;
	}
	.bottom-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.55rem;
	}
	.link-btn {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
	}
	.muted {
		color: var(--text-muted);
		margin: 0;
	}
	.muted a {
		color: var(--accent);
	}
</style>
