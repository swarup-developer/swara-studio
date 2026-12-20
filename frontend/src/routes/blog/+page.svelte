<script lang="ts">
	import { base } from '$app/paths';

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

	let posts = $state<BlogPost[]>([]);
	let tag = $state('All');
	let search = $state('');
	let loading = $state(true);
	let loadError = $state('');
	let shareNotice = $state('');

	const tags = $derived(['All', ...new Set(posts.map((p) => p.tag))]);
	const featuredPost = $derived(posts.find((p) => p.featured) ?? posts[0] ?? null);

	const filtered = $derived(
		posts.filter((p) => {
			const matchTag = tag === 'All' || p.tag === tag;
			const q = search.trim().toLowerCase();
			const matchQ =
				!q ||
				p.title.toLowerCase().includes(q) ||
				p.excerpt.toLowerCase().includes(q) ||
				p.author.toLowerCase().includes(q) ||
				p.tag.toLowerCase().includes(q);
			return matchTag && matchQ;
		})
	);

	function wordCount(body: string): number {
		const trimmed = body.trim();
		return trimmed ? trimmed.split(/\s+/).length : 0;
	}

	function readMins(body: string): number {
		return Math.max(1, Math.ceil(wordCount(body) / 180));
	}

	function formatDate(raw: string): string {
		const d = new Date(raw);
		if (Number.isNaN(d.getTime())) return raw;
		return d.toLocaleDateString('en-US', { year: 'numeric', month: 'short', day: 'numeric' });
	}

	function postUrl(slug: string): string {
		return new URL(`${base}/blog/post/?slug=${encodeURIComponent(slug)}`, location.origin).toString();
	}

	async function sharePost(post: BlogPost) {
		const url = postUrl(post.slug);
		try {
			if (navigator.share) {
				await navigator.share({ title: post.title, text: post.excerpt, url });
				shareNotice = `Shared "${post.title}".`;
			} else {
				await navigator.clipboard.writeText(url);
				shareNotice = `Link copied for "${post.title}".`;
			}
		} catch (err) {
			if (err instanceof DOMException && err.name === 'AbortError') return;
			try {
				await navigator.clipboard.writeText(url);
				shareNotice = `Link copied for "${post.title}".`;
			} catch {
				shareNotice = `Copy this link to share: ${url}`;
			}
		}
	}

	async function loadPosts() {
		loading = true;
		loadError = '';
		try {
			const res = await fetch(`${base}/api/blog`);
			if (!res.ok) throw new Error('Could not load blog posts.');
			posts = (await res.json()) as BlogPost[];
		} catch {
			loadError = 'Could not load blog posts. Please retry.';
		} finally {
			loading = false;
		}
	}

	let started = false;
	$effect(() => {
		if (started) return;
		started = true;
		void loadPosts();
	});
</script>

<svelte:head>
	<title>Blog &amp; Announcements — Swara Studio</title>
	<link rel="alternate" type="application/rss+xml" title="Swara Studio Blog" href={`${base}/api/blog/feed.xml`} />
</svelte:head>

<main class="blog-wrap">
	<section class="blog-hero">
		<span class="eyebrow">Swara Studio Blog</span>
		<h1>News, updates &amp; stories</h1>
		<p>Announcements, feature releases, music tips, and accessibility notes from our team. <a href={`${base}/api/blog/feed.xml`}>RSS feed</a></p>
		<label class="blog-search">
			<span class="sr-only">Search blog posts</span>
			<input type="search" placeholder="Search updates & announcements…" bind:value={search} />
		</label>
	</section>

	{#if shareNotice}
		<p class="share-status" role="status">{shareNotice}</p>
	{/if}

	{#if !loading && featuredPost && tag === 'All' && !search.trim()}
		<article class="featured-card">
			<a class="card-main" href={`${base}/blog/post/?slug=${encodeURIComponent(featuredPost.slug)}`}>
				<span class="tag-pill featured">{featuredPost.tag} · Featured</span>
				<h2>{featuredPost.title}</h2>
				<p>{featuredPost.excerpt}</p>
			</a>
			<div class="card-footer">
				<div class="meta">
					<strong>{featuredPost.author}</strong>
					<span>· Posted {formatDate(featuredPost.published_at)}</span>
					<span>· {wordCount(featuredPost.body)} words</span>
					<span>· {readMins(featuredPost.body)} min read</span>
				</div>
				<button type="button" class="btn btn-tiny share-btn" onclick={() => void sharePost(featuredPost)}>
					Share
				</button>
			</div>
		</article>
	{/if}

	<div class="filter-bar" role="group" aria-label="Filter posts by tag">
		{#each tags as t (t)}
			<button
				type="button"
				class={['btn', 'btn-tiny', tag === t && 'btn-primary']}
				onclick={() => (tag = t)}
			>
				{t}
			</button>
		{/each}
	</div>

	{#if loadError}
		<p role="alert">{loadError}</p><button class="btn" onclick={loadPosts}>Retry</button>
	{:else if loading}
		<p class="muted">Loading announcements…</p>
	{:else if filtered.length === 0}
		<p class="muted">No blog posts match your filter yet.</p>
	{:else}
		<section class="posts-grid" aria-label="Latest blog posts">
			{#each filtered as post (post.slug)}
				<article class="post-card">
					<a class="card-main" href={`${base}/blog/post/?slug=${encodeURIComponent(post.slug)}`}>
						<span class="tag-pill">{post.tag}</span>
						<h3>{post.title}</h3>
						<p>{post.excerpt}</p>
					</a>
					<div class="card-footer">
						<div class="meta">
							<span>{post.author}</span>
							<span>· {formatDate(post.published_at)}</span>
							<span>· {wordCount(post.body)} words</span>
							<span>· {readMins(post.body)} min</span>
						</div>
						<button type="button" class="btn btn-tiny share-btn" onclick={() => void sharePost(post)}>
							Share<span class="sr-only"> {post.title}</span>
						</button>
					</div>
				</article>
			{/each}
		</section>
	{/if}
</main>

<style>
	.blog-wrap {
		max-width: 1180px;
		width: 100%;
		margin: 0 auto;
		padding: 2rem 1.25rem 3.5rem;
		display: flex;
		flex-direction: column;
		gap: 1.5rem;
	}
	.blog-hero {
		text-align: center;
		padding: 2.25rem 1.5rem;
		border-radius: 20px;
		background:
			radial-gradient(circle at 20% 20%, rgba(242, 183, 73, 0.14), transparent 50%),
			radial-gradient(circle at 85% 80%, rgba(79, 209, 197, 0.12), transparent 50%),
			var(--bg-elev);
		border: 1px solid var(--border);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.75rem;
	}
	.eyebrow {
		font-size: 0.78rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--secondary);
	}
	.blog-hero h1 {
		margin: 0;
		font-size: clamp(1.9rem, 4vw, 2.75rem);
		letter-spacing: -0.02em;
	}
	.blog-hero p {
		margin: 0;
		color: var(--text-muted);
		max-width: 56ch;
	}
	.blog-search {
		width: 100%;
		max-width: 560px;
		margin-top: 0.4rem;
	}
	.blog-search input {
		width: 100%;
		min-height: 48px;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--text);
		padding: 0.55rem 1.2rem;
		font: inherit;
	}
	.share-status {
		margin: 0;
		padding: 0.55rem 0.9rem;
		border-radius: 10px;
		background: var(--bg-elev);
		border: 1px solid var(--secondary);
		color: var(--secondary);
		font-size: 0.9rem;
		font-weight: 600;
	}
	.featured-card {
		background: var(--bg-elev);
		border: 1px solid var(--accent);
		border-radius: 20px;
		padding: 1.85rem;
		display: flex;
		flex-direction: column;
		gap: 1rem;
		box-shadow: var(--shadow);
	}
	.card-main {
		text-decoration: none;
		color: inherit;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
		flex: 1;
	}
	.featured-card .card-main:hover h2,
	.post-card .card-main:hover h3 {
		color: var(--accent);
	}
	.featured-card h2 {
		margin: 0;
		font-size: clamp(1.45rem, 3vw, 2rem);
		line-height: 1.2;
	}
	.featured-card p {
		margin: 0;
		color: var(--text-muted);
		font-size: 1.02rem;
		line-height: 1.55;
		max-width: 72ch;
	}
	.tag-pill {
		align-self: flex-start;
		font-size: 0.72rem;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		padding: 0.22rem 0.6rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--border);
		color: var(--secondary);
	}
	.tag-pill.featured {
		color: var(--accent);
		border-color: var(--accent);
	}
	.filter-bar {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
	}
	.posts-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
		gap: 1.15rem;
	}
	.post-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.4rem;
		display: flex;
		flex-direction: column;
		gap: 0.85rem;
		transition: border-color 0.14s ease, transform 0.12s ease;
	}
	.post-card:hover {
		border-color: var(--accent);
		transform: translateY(-2px);
	}
	.post-card h3 {
		margin: 0;
		font-size: 1.2rem;
		line-height: 1.3;
	}
	.post-card p {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.92rem;
		line-height: 1.55;
	}
	.card-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 0.6rem;
		padding-top: 0.65rem;
		border-top: 1px solid var(--border);
	}
	.meta {
		font-size: 0.82rem;
		color: var(--text-muted);
		display: flex;
		flex-wrap: wrap;
		gap: 0.35rem;
	}
	.share-btn {
		flex-shrink: 0;
	}
	.muted {
		color: var(--text-muted);
		margin: 0;
	}
</style>
