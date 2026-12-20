<script lang="ts">
	import { base } from '$app/paths';
	import { page } from '$app/state';
	import { safeInline } from '$lib/markup';

	interface BlogPost {
		slug: string;
		tag: string;
		title: string;
		excerpt: string;
		body: string;
		author: string;
		featured: boolean;
		published_at: string;
	}

	let post = $state<BlogPost | null>(null);
	let recent = $state<BlogPost[]>([]);
	let loading = $state(true);
	let error = $state('');
	let shareNotice = $state('');

	const words = $derived(
		post && post.body.trim() ? post.body.trim().split(/\s+/).length : 0
	);
	const readMins = $derived(Math.max(1, Math.ceil(words / 180)));

	function formatDate(raw: string): string {
		const d = new Date(raw);
		if (Number.isNaN(d.getTime())) return raw;
		return d.toLocaleDateString('en-US', { year: 'numeric', month: 'short', day: 'numeric' });
	}

	async function shareCurrentPost() {
		if (!post) return;
		const url = location.href;
		try {
			if (navigator.share) {
				await navigator.share({ title: post.title, text: post.excerpt, url });
				shareNotice = 'Post shared!';
			} else {
				await navigator.clipboard.writeText(url);
				shareNotice = 'Post link copied to clipboard!';
			}
		} catch (err) {
			if (err instanceof DOMException && err.name === 'AbortError') return;
			try {
				await navigator.clipboard.writeText(url);
				shareNotice = 'Post link copied to clipboard!';
			} catch {
				shareNotice = `Copy this link: ${url}`;
			}
		}
	}

	function escapeHtml(raw: string): string {
		return raw
			.replace(/&/g, '&amp;')
			.replace(/</g, '&lt;')
			.replace(/>/g, '&gt;')
			.replace(/"/g, '&quot;');
	}

	function formatInline(raw: string): string { return safeInline(raw, base, "blog"); }

	const renderedHtml = $derived.by(() => {
		if (!post) return '';
		const lines = post.body.split(/\r?\n/);
		const out: string[] = [];
		let inUl = false;
		let inOl = false;
		const closeLists = () => {
			if (inUl) { out.push('</ul>'); inUl = false; }
			if (inOl) { out.push('</ol>'); inOl = false; }
		};
		for (const rawLine of lines) {
			const line = rawLine.trim();
			if (!line) { closeLists(); continue; }
			if (line.startsWith('### ')) { closeLists(); out.push(`<h3>${formatInline(line.slice(4))}</h3>`); }
			else if (line.startsWith('## ')) { closeLists(); out.push(`<h2>${formatInline(line.slice(3))}</h2>`); }
			else if (line.startsWith('> ')) { closeLists(); out.push(`<blockquote>${formatInline(line.slice(2))}</blockquote>`); }
			else if (line.startsWith('- ') || line.startsWith('* ')) {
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

	let loadVersion = 0;
	async function loadSlug(slug: string) {
		const version = ++loadVersion;
		post = null; recent = [];
		loading = true;
		error = '';
		try {
			const [pRes, allRes] = await Promise.all([
				fetch(`${base}/api/blog/${encodeURIComponent(slug)}`),
				fetch(`${base}/api/blog`)
			]);
			if (version !== loadVersion) return;
			if (!pRes.ok) {
				error = 'Blog post not found.';
				post = null;
			} else {
				const data = (await pRes.json()) as BlogPost;
				if (version !== loadVersion) return;
				post = data;
			}
			if (allRes.ok) {
				const all = (await allRes.json()) as BlogPost[];
				if (version !== loadVersion) return;
				recent = all.filter((p) => p.slug !== slug).slice(0, 5);
			}
		} catch {
			if (version === loadVersion) error = 'Could not load blog post.';
		} finally {
			if (version === loadVersion) loading = false;
		}
	}

	$effect(() => { void loadSlug(page.url.searchParams.get('slug') ?? 'introducing-swara-studio'); });
</script>

<svelte:head>
	<title>{post ? `${post.title} — Swara Studio Blog` : 'Blog Post — Swara Studio'}</title>
</svelte:head>

<main class="post-wrap">
	<nav class="breadcrumb" aria-label="Breadcrumb">
		<a href={`${base}/blog/`}>Blog &amp; Announcements</a>
		<span aria-hidden="true">›</span>
		{#if post}
			<span>{post.tag}</span>
			<span aria-hidden="true">›</span>
			<span aria-current="page">{post.title}</span>
		{/if}
	</nav>

	<div class="post-grid">
		<article class="post-article">
			{#if loading}
				<p class="muted">Loading post…</p>
			{:else if error}
				<h1>{error}</h1>
				<a class="btn btn-primary link-btn" href={`${base}/blog/`}>← Back to Blog</a>
			{:else if post}
				<span class="tag-pill">{post.tag}</span>
				<h1>{post.title}</h1>
				<p class="excerpt">{post.excerpt}</p>
				<div class="byline">
					<span class="avatar" aria-hidden="true">{post.author.slice(0, 1).toUpperCase()}</span>
					<div class="byline-info">
						<strong>{post.author}</strong>
						<small>Posted {formatDate(post.published_at)} · {words} words · {readMins} min read</small>
					</div>
					<button type="button" class="btn btn-tiny share-post-btn" onclick={() => void shareCurrentPost()}>
						Share
					</button>
				</div>
				{#if shareNotice}
					<p class="share-status" role="status">{shareNotice}</p>
				{/if}
				<div class="post-body">{@html renderedHtml}</div>
			{/if}
		</article>

		<aside class="sidebar">
			<div class="side-card">
				<h2>Recent updates</h2>
				{#if recent.length === 0}
					<p class="muted">More updates coming soon.</p>
				{:else}
					<ul>
						{#each recent as r (r.slug)}
							<li>
								<a href={`${base}/blog/post/?slug=${encodeURIComponent(r.slug)}`}>
									<strong>{r.title}</strong>
									<small>{r.tag} • {r.published_at}</small>
								</a>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		</aside>
	</div>
</main>

<style>
	.post-wrap {
		max-width: 1160px;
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
		font-size: 0.86rem;
		color: var(--text-muted);
	}
	.breadcrumb a {
		color: var(--accent);
		text-decoration: none;
		font-weight: 600;
	}
	.post-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 300px;
		gap: 1.5rem;
		align-items: start;
	}
	@media (max-width: 900px) {
		.post-grid {
			grid-template-columns: 1fr;
		}
	}
	.post-article {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 2rem;
	}
	.tag-pill {
		font-size: 0.74rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--secondary);
	}
	h1 {
		margin: 0.35rem 0 0.65rem;
		font-size: clamp(1.7rem, 3vw, 2.3rem);
		line-height: 1.18;
	}
	.excerpt {
		margin: 0 0 1.25rem;
		font-size: 1.08rem;
		color: var(--text-muted);
	}
	.byline {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.75rem;
		padding: 0.85rem 1rem;
		border-radius: 12px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		margin-bottom: 1rem;
	}
	.byline-info {
		flex: 1;
		min-width: 12rem;
	}
	.share-status {
		margin: 0 0 1.25rem;
		color: var(--secondary);
		font-size: 0.88rem;
		font-weight: 600;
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
	.post-body :global(h2) {
		margin: 1.5rem 0 0.6rem;
		font-size: 1.32rem;
		color: var(--accent);
	}
	.post-body :global(p) {
		margin: 0 0 0.95rem;
		line-height: 1.72;
	}
	.post-body :global(ul),
	.post-body :global(ol) {
		margin: 0 0 1rem;
		padding-left: 1.4rem;
		line-height: 1.65;
	}
	.post-body :global(blockquote) {
		margin: 1rem 0;
		padding: 0.85rem 1rem;
		border-left: 4px solid var(--accent);
		background: var(--bg-input);
		border-radius: 0 10px 10px 0;
		color: var(--text-muted);
	}
	.post-body :global(a) {
		color: var(--secondary);
		font-weight: 600;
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
	.side-card a {
		text-decoration: none;
	}
	.side-card a strong {
		display: block;
		color: var(--accent);
		font-size: 0.92rem;
	}
	.side-card a small {
		display: block;
		color: var(--text-muted);
		font-size: 0.78rem;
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
