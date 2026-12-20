<script lang="ts">
	import { base } from '$app/paths';
	import { page } from '$app/state';
	import { safeInline } from '$lib/markup';

	interface HelpArticle {
		slug: string;
		category: string;
		title: string;
		summary: string;
		body: string;
		author: string;
		updated_at: string;
	}

	let article = $state<HelpArticle | null>(null);
	let related = $state<HelpArticle[]>([]);
	let loading = $state(true);
	let error = $state('');
	let feedback = $state<'yes' | 'no' | null>(null);

	const readMinutes = $derived(
		article ? Math.max(1, Math.ceil(article.body.trim().split(/\s+/).length / 180)) : 1
	);

	function escapeHtml(raw: string): string {
		return raw
			.replace(/&/g, '&amp;')
			.replace(/</g, '&lt;')
			.replace(/>/g, '&gt;')
			.replace(/"/g, '&quot;');
	}

	function formatInline(raw: string): string { return safeInline(raw, base, "help"); }

	// Render clean, blog-style HTML from markdown-lite article body
	const renderedHtml = $derived.by(() => {
		if (!article) return '';
		const lines = article.body.split(/\r?\n/);
		const out: string[] = [];
		let inUl = false;
		let inOl = false;

		const closeLists = () => {
			if (inUl) { out.push('</ul>'); inUl = false; }
			if (inOl) { out.push('</ol>'); inOl = false; }
		};

		for (const rawLine of lines) {
			const line = rawLine.trim();
			if (!line) {
				closeLists();
				continue;
			}
			if (line.startsWith('### ')) {
				closeLists();
				out.push(`<h3>${formatInline(line.slice(4))}</h3>`);
			} else if (line.startsWith('## ')) {
				closeLists();
				out.push(`<h2>${formatInline(line.slice(3))}</h2>`);
			} else if (line.startsWith('> ')) {
				closeLists();
				out.push(`<blockquote>${formatInline(line.slice(2))}</blockquote>`);
			} else if (line.startsWith('- ') || line.startsWith('* ')) {
				if (inOl) { out.push('</ol>'); inOl = false; }
				if (!inUl) { out.push('<ul>'); inUl = true; }
				out.push(`<li>${formatInline(line.slice(2))}</li>`);
			} else if (/^\d+\.\s+/.test(line)) {
				if (inUl) { out.push('</ul>'); inUl = false; }
				if (!inOl) { out.push('<ol>'); inOl = true; }
				out.push(`<li>${formatInline(line.replace(/^\d+\.\s+/, ''))}</li>`);
			} else {
				closeLists();
				out.push(`<p>${formatInline(line)}</p>`);
			}
		}
		closeLists();
		return out.join('\n');
	});

	async function loadBySlug(slug: string) {
		loading = true;
		error = '';
		feedback = null;
		try {
			const [artRes, allRes] = await Promise.all([
				fetch(`${base}/api/help/${encodeURIComponent(slug)}`),
				fetch(`${base}/api/help`)
			]);
			if (!artRes.ok) {
				error = 'Article not found.';
				article = null;
			} else {
				article = (await artRes.json()) as HelpArticle;
			}
			if (allRes.ok) {
				const all = (await allRes.json()) as HelpArticle[];
				related = all.filter((a) => a.slug !== slug).slice(0, 5);
			}
		} catch {
			error = 'Could not load this article. Please try again.';
		} finally {
			loading = false;
		}
	}

	$effect(() => { void loadBySlug(page.url.searchParams.get('slug') ?? 'getting-started'); });
</script>

<svelte:head>
	<title>{article ? `${article.title} — Help Center` : 'Help Article — Swara Studio'}</title>
</svelte:head>

<main class="reader-wrap">
	<nav class="breadcrumb" aria-label="Breadcrumb">
		<a href={`${base}/help/`}>Help Center</a>
		<span aria-hidden="true">›</span>
		{#if article}
			<span>{article.category}</span>
			<span aria-hidden="true">›</span>
			<span aria-current="page">{article.title}</span>
		{:else}
			<span>Article</span>
		{/if}
	</nav>

	<div class="reader-grid">
		<article class="article-card">
			{#if loading}
				<p class="muted">Loading article…</p>
			{:else if error}
				<h1>{error}</h1>
				<p class="muted">The article may have been moved or deleted.</p>
				<a class="btn btn-primary link-btn" href={`${base}/help/`}>← Back to Help Center</a>
			{:else if article}
				<span class="cat-pill">{article.category}</span>
				<h1>{article.title}</h1>
				<p class="lead">{article.summary}</p>

				<div class="byline">
					<span class="avatar" aria-hidden="true">{article.author.slice(0, 1).toUpperCase()}</span>
					<div>
						<strong>Written by {article.author}</strong>
						<small>Updated {article.updated_at} • {readMinutes} min read</small>
					</div>
				</div>

				<div class="article-body">
					{@html renderedHtml}
				</div>

				<section class="feedback-box" aria-label="Article feedback">
					<h2>Was this article helpful?</h2>
					{#if feedback}
						<p class="feedback-thanks" role="status">Thank you for your feedback!</p>
					{:else}
						<div class="feedback-btns">
							<button type="button" class="btn" onclick={() => (feedback = 'yes')}>Yes</button>
							<button type="button" class="btn" onclick={() => (feedback = 'no')}>No</button>
						</div>
					{/if}
				</section>
			{/if}
		</article>

		<aside class="sidebar">
			<div class="side-card">
				<h2>Related articles</h2>
				{#if related.length === 0}
					<p class="muted">No other articles yet.</p>
				{:else}
					<ul>
						{#each related as r (r.slug)}
							<li>
								<a href={`${base}/help/article/?slug=${encodeURIComponent(r.slug)}`}>
									<strong>{r.title}</strong>
									<small>{r.category} • {r.author}</small>
								</a>
							</li>
						{/each}
					</ul>
				{/if}
			</div>

			<div class="side-card">
				<h2>Need direct help?</h2>
				<p class="muted">Send a message to the Swara Studio team.</p>
				<a class="btn btn-secondary link-btn" href={`${base}/contact/`}>Contact Us</a>
			</div>
		</aside>
	</div>
</main>

<style>
	.reader-wrap {
		max-width: 1180px;
		width: 100%;
		margin: 0 auto;
		padding: 1.5rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.25rem;
	}
	.breadcrumb {
		display: flex;
		flex-wrap: wrap;
		gap: 0.45rem;
		align-items: center;
		font-size: 0.86rem;
		color: var(--text-muted);
	}
	.breadcrumb a {
		color: var(--accent);
		text-decoration: none;
		font-weight: 600;
	}
	.breadcrumb a:hover {
		text-decoration: underline;
	}
	.reader-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 300px;
		gap: 1.5rem;
		align-items: start;
	}
	@media (max-width: 900px) {
		.reader-grid {
			grid-template-columns: 1fr;
		}
	}
	.article-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 2rem;
	}
	.cat-pill {
		display: inline-block;
		font-size: 0.74rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--secondary);
		margin-bottom: 0.5rem;
	}
	h1 {
		margin: 0 0 0.65rem;
		font-size: clamp(1.6rem, 3vw, 2.15rem);
		line-height: 1.2;
	}
	.lead {
		margin: 0 0 1.25rem;
		font-size: 1.04rem;
		color: var(--text-muted);
	}
	.byline {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		padding: 0.85rem 1rem;
		border-radius: 12px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		margin-bottom: 1.5rem;
	}
	.avatar {
		width: 40px;
		height: 40px;
		border-radius: 999px;
		background: var(--accent);
		color: var(--accent-ink);
		display: grid;
		place-items: center;
		font-weight: 800;
	}
	.byline strong {
		display: block;
		font-size: 0.92rem;
	}
	.byline small {
		display: block;
		font-size: 0.8rem;
		color: var(--text-muted);
	}
	.article-body :global(h2) {
		margin: 1.5rem 0 0.6rem;
		font-size: 1.32rem;
		color: var(--accent);
	}
	.article-body :global(h3) {
		margin: 1.2rem 0 0.45rem;
		font-size: 1.12rem;
	}
	.article-body :global(p) {
		margin: 0 0 0.9rem;
		line-height: 1.72;
	}
	.article-body :global(ul),
	.article-body :global(ol) {
		margin: 0 0 1rem;
		padding-left: 1.4rem;
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
		line-height: 1.6;
	}
	.article-body :global(blockquote) {
		margin: 1rem 0;
		padding: 0.85rem 1rem;
		border-left: 4px solid var(--accent);
		background: var(--bg-input);
		border-radius: 0 10px 10px 0;
		color: var(--text-muted);
	}
	.article-body :global(a) {
		color: var(--secondary);
		font-weight: 600;
		text-decoration: underline;
	}
	.feedback-box {
		margin-top: 2rem;
		padding-top: 1.25rem;
		border-top: 1px solid var(--border);
	}
	.feedback-box h2 {
		margin: 0 0 0.65rem;
		font-size: 1rem;
	}
	.feedback-btns {
		display: flex;
		gap: 0.5rem;
	}
	.feedback-thanks {
		margin: 0;
		color: var(--secondary);
		font-weight: 600;
	}
	.sidebar {
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}
	.side-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.25rem;
	}
	.side-card h2 {
		margin: 0 0 0.75rem;
		font-size: 1rem;
	}
	.side-card ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0.65rem;
	}
	.side-card a strong {
		display: block;
		font-size: 0.92rem;
		color: var(--accent);
	}
	.side-card a small {
		display: block;
		font-size: 0.78rem;
		color: var(--text-muted);
	}
	.side-card a {
		text-decoration: none;
	}
	.side-card a:hover strong {
		text-decoration: underline;
	}
	.link-btn {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
		margin-top: 0.5rem;
	}
	.muted {
		color: var(--text-muted);
		margin: 0;
	}
</style>
