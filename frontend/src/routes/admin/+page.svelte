<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';
	import { fetchCurrentUser } from '$lib/auth';
	import AdminCrm from '$lib/components/AdminCrm.svelte';

	interface HelpArticle {
		slug: string;
		category: string;
		title: string;
		summary: string;
		body: string;
		author: string;
		updated_at: string;
	}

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

	interface UserInfo {
		username: string;
		display_name: string;
		role: string;
		has_password: boolean;
		setup_pending: boolean;
		created_at: number;
	}

	interface ReportRow {
		id: string;
		kind: string;
		reporter_name: string;
		reporter_email: string;
		target_ref: string;
		details: string;
		status: string;
	}

	interface ContactRow {
		id: string;
		name: string;
		email: string;
		subject: string;
		message: string;
		status: string;
	}

	interface Stats {
		total_reports: number;
		total_contacts: number;
		total_articles: number;
		total_users: number;
		total_blog_posts: number;
	}

	type AdminTab = 'overview' | 'blog' | 'articles' | 'inbox' | 'crm' | 'users' | 'settings';

	let token = $state('');
	let signedInUser = $state('');
	let signedInDisplay = $state('');
	let signedInRole = $state('');
	let blockedMemberEmail = $state('');

	onMount(async () => {
		const siteUser = await fetchCurrentUser();
		if (siteUser && siteUser.role === 'member') {
			blockedMemberEmail = siteUser.username;
		}
	});
	let loginUser = $state('titanium');
	let loginPass = $state('');
	let loginError = $state('');

	let activeTab = $state<AdminTab>('overview');
	let stats = $state<Stats>({ total_reports: 0, total_contacts: 0, total_articles: 0, total_users: 0, total_blog_posts: 0 });
	let blogPosts = $state<BlogPost[]>([]);
	let articles = $state<HelpArticle[]>([]);
	let users = $state<UserInfo[]>([]);
	let reports = $state<ReportRow[]>([]);
	let contacts = $state<ContactRow[]>([]);

	// Blog form
	let bSlug = $state('');
	let bTitle = $state('');
	let bTag = $state('Announcement');
	let bAuthor = $state('');
	let bExcerpt = $state('');
	let bBody = $state('');
	let bFeatured = $state(false);
	let bStatus = $state('');

	// Help article form
	let slug = $state('');
	let title = $state('');
	let category = $state('Basics');
	let author = $state('');
	let summary = $state('');
	let body = $state('');
	let status = $state('');

	// Users form
	let newUsername = $state('');
	let newDisplayName = $state('');
	let newRole = $state<'writer' | 'reader'>('writer');
	let inviteLink = $state('');
	let userStatus = $state('');

	// Site settings form
	let setBanner = $state('');
	let setEmail = $state('');
	let setTagline = $state('');
	let setStatus = $state('');
	let setMode = $state('online');
	let savedMode = $state('online');
	let setMaintenance = $state('');
	let settingsBusy = $state(false);

	const authHeaders = () => ({
		'Content-Type': 'application/json',
		Authorization: `Bearer ${token}`
	});

	async function loadAll(includeSettings = false) {
		const [sRes, bRes, hRes, stRes] = await Promise.all([
			fetch(`${base}/api/admin/stats`, { headers: authHeaders() }),
			fetch(`${base}/api/blog`, { headers: authHeaders() }),
			fetch(`${base}/api/help`, { headers: authHeaders() }),
			includeSettings ? fetch(`${base}/api/site-settings`) : null
		]);
		if (sRes.status === 401) { await logout(); loginError = "Session expired. Please sign in again."; return; }
		if (sRes.ok) stats = (await sRes.json()) as Stats;
		if (bRes.ok) blogPosts = (await bRes.json()) as BlogPost[];
		if (hRes.ok) articles = (await hRes.json()) as HelpArticle[];
		if (stRes?.ok) {
			const map = (await stRes.json()) as Record<string, string>;
			setBanner = map.site_banner ?? '';
			setMode = savedMode = map.site_mode ?? 'online';
			setMaintenance = map.maintenance_message ?? '';
			setEmail = map.contact_email ?? '';
			setTagline = map.site_tagline ?? '';
		}
		if (signedInRole === 'owner' && token) {
			const [uRes, rRes, cRes] = await Promise.all([
				fetch(`${base}/api/admin/users`, { headers: { Authorization: `Bearer ${token}` } }),
				fetch(`${base}/api/admin/reports`, { headers: { Authorization: `Bearer ${token}` } }),
				fetch(`${base}/api/admin/contacts`, { headers: { Authorization: `Bearer ${token}` } })
			]);
			if (uRes.ok) users = (await uRes.json()) as UserInfo[];
			if (rRes.ok) reports = (await rRes.json()) as ReportRow[];
			if (cRes.ok) contacts = (await cRes.json()) as ContactRow[];
		}
	}

	async function login(e: SubmitEvent) {
		e.preventDefault();
		loginError = '';
		try {
			const res = await fetch(`${base}/api/admin/login`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ username: loginUser, password: loginPass })
			});
			const data = (await res.json()) as {
				token?: string;
				username?: string;
				display_name?: string;
				role?: string;
				error?: string;
			};
			if (!res.ok || !data.token) {
				loginError = data.error ?? 'Invalid username or password.';
				return;
			}
			token = data.token;
			signedInUser = data.username ?? loginUser;
			signedInDisplay = data.display_name ?? signedInUser;
			signedInRole = data.role ?? 'reader';
			author = signedInDisplay;
			bAuthor = signedInDisplay;
			sessionStorage.setItem('swara-admin-token', token);
			sessionStorage.setItem('swara-admin-user', signedInUser);
			sessionStorage.setItem('swara-admin-display', signedInDisplay);
			sessionStorage.setItem('swara-admin-role', signedInRole);
			loginPass = '';
			await loadAll(true);
		} catch {
			loginError = 'Could not reach the server.';
		}
	}

	async function logout() {
		try {
			await fetch(`${base}/api/admin/logout`, { method: 'POST', headers: { Authorization: `Bearer ${token}` } });
		} catch { /* ignore */ }
		token = '';
		users = []; reports = []; contacts = []; inviteLink = '';
		activeTab = 'overview';
		signedInUser = '';
		signedInDisplay = '';
		signedInRole = '';
		sessionStorage.removeItem('swara-admin-token');
		sessionStorage.removeItem('swara-admin-user');
		sessionStorage.removeItem('swara-admin-display');
		sessionStorage.removeItem('swara-admin-role');
	}

	// Blog CRUD
	function editBlog(p: BlogPost) {
		activeTab = 'blog';
		bSlug = p.slug; bTitle = p.title; bTag = p.tag; bAuthor = p.author;
		bExcerpt = p.excerpt; bBody = p.body; bFeatured = p.featured;
		bStatus = `Editing "${p.title}"`;
		window.scrollTo({ top: 0, behavior: 'smooth' });
	}
	async function saveBlog(e: SubmitEvent) {
		e.preventDefault();
		const res = await fetch(`${base}/api/admin/blog`, {
			method: 'POST',
			headers: authHeaders(),
			body: JSON.stringify({ slug: bSlug || undefined, tag: bTag, title: bTitle, excerpt: bExcerpt, body: bBody, author: bAuthor || signedInDisplay, featured: bFeatured })
		});
		const data = (await res.json()) as BlogPost & { error?: string };
		if (!res.ok) { bStatus = data.error ?? 'Failed to publish post.'; return; }
		bStatus = `Published "${data.title}"!`;
		bSlug = data.slug;
		await loadAll();
	}
	async function deleteBlog(s: string) {
		if (!confirm(`Delete blog post "${s}"?`)) return;
		try { const res = await fetch(`${base}/api/admin/blog/${encodeURIComponent(s)}`, { method: 'DELETE', headers: authHeaders() }); if (!res.ok) throw new Error("Could not delete post."); bStatus = "Post deleted."; } catch { bStatus = "Could not delete post."; return; }
		await loadAll();
	}

	// Help CRUD
	function editArticle(a: HelpArticle) {
		activeTab = 'articles';
		slug = a.slug; title = a.title; category = a.category; author = a.author;
		summary = a.summary; body = a.body;
		status = `Editing "${a.title}"`;
		window.scrollTo({ top: 0, behavior: 'smooth' });
	}
	async function saveArticle(e: SubmitEvent) {
		e.preventDefault();
		const res = await fetch(`${base}/api/admin/help`, {
			method: 'POST',
			headers: authHeaders(),
			body: JSON.stringify({ slug: slug || undefined, title, category, author: author || signedInDisplay, summary, body })
		});
		const data = (await res.json()) as HelpArticle & { error?: string };
		if (!res.ok) { status = data.error ?? 'Failed to save article.'; return; }
		status = `Published "${data.title}"!`;
		slug = data.slug;
		await loadAll();
	}
	async function deleteArticle(s: string) {
		if (!confirm(`Delete article "${s}"?`)) return;
		try {
			const res = await fetch(`${base}/api/admin/help/${encodeURIComponent(s)}`, { method: 'DELETE', headers: { Authorization: `Bearer ${token}` } });
			if (!res.ok) {
				const d = await res.json().catch(() => ({}));
				alert(d.error ?? `Failed to delete article "${s}" (HTTP ${res.status}).`);
				return;
			}
			await loadAll();
		} catch {
			alert('Network error while deleting article.');
		}
	}

	// Inbox status updates
	async function setReportState(id: string, next: string) {
		try {
			const res = await fetch(`${base}/api/admin/reports/${encodeURIComponent(id)}/status`, { method: 'POST', headers: authHeaders(), body: JSON.stringify({ status: next }) });
			if (!res.ok) {
				const d = await res.json().catch(() => ({}));
				alert(d.error ?? `Failed to update report status (HTTP ${res.status}).`);
				return;
			}
			await loadAll();
		} catch {
			alert('Network error while updating report status.');
		}
	}
	async function setContactState(id: string, next: string) {
		try {
			const res = await fetch(`${base}/api/admin/contacts/${encodeURIComponent(id)}/status`, { method: 'POST', headers: authHeaders(), body: JSON.stringify({ status: next }) });
			if (!res.ok) {
				const d = await res.json().catch(() => ({}));
				alert(d.error ?? `Failed to update contact status (HTTP ${res.status}).`);
				return;
			}
			await loadAll();
		} catch {
			alert('Network error while updating contact status.');
		}
	}

	// Users
	async function createUser(e: SubmitEvent) {
		e.preventDefault();
		userStatus = ''; inviteLink = '';
		const res = await fetch(`${base}/api/admin/users`, {
			method: 'POST',
			headers: authHeaders(),
			body: JSON.stringify({ username: newUsername, display_name: newDisplayName, role: newRole })
		});
		const data = (await res.json()) as { username?: string; setup_url?: string; error?: string };
		if (!res.ok) { userStatus = data.error ?? 'Could not create user.'; return; }
		inviteLink = `${location.origin}${data.setup_url ?? ''}`;
		userStatus = `Created "${data.username}". Share this one-time setup link:`;
		newUsername = ''; newDisplayName = '';
		await loadAll();
	}
	async function resetLink(u: string) {
		if (!confirm(`Reset password for "${u}" and sign out all of their sessions?`)) return;
		const res = await fetch(`${base}/api/admin/users/${encodeURIComponent(u)}/reset-link`, { method: 'POST', headers: { Authorization: `Bearer ${token}` } });
		const data = (await res.json()) as { setup_url?: string; error?: string };
		if (res.ok && data.setup_url) {
			inviteLink = `${location.origin}${data.setup_url}`;
			userStatus = `New one-time setup link generated for "${u}":`;
			await loadAll();
		} else { userStatus = data.error ?? 'Could not reset account.'; }
	}
	async function removeUser(u: string) {
		if (!confirm(`Delete user "${u}"?`)) return;
		try {
			const res = await fetch(`${base}/api/admin/users/${encodeURIComponent(u)}`, { method: 'DELETE', headers: { Authorization: `Bearer ${token}` } });
			if (!res.ok) throw new Error('Could not delete account.');
			userStatus = 'Account deleted.';
			await loadAll();
		} catch { userStatus = 'Could not delete account.'; }
	}

	// Site settings
	async function saveSettings(e: SubmitEvent) {
		e.preventDefault();
		if (settingsBusy) return;
		if (setMode !== savedMode && setMode !== 'online' && !confirm('Make the public website unavailable? The admin console will remain accessible.')) return;
		setStatus = 'Saving settings...';
		settingsBusy = true;
		try {
			const res = await fetch(`${base}/api/admin/settings`, {
				method: 'POST', headers: authHeaders(),
				body: JSON.stringify({ site_banner: setBanner, contact_email: setEmail, site_tagline: setTagline, site_mode: setMode, maintenance_message: setMaintenance })
			});
			const data = await res.json();
			if (!res.ok) throw new Error(data.error ?? 'Could not save settings.');
			savedMode = data.site_mode;
			setStatus = 'Saved. Public site mode: ' + savedMode + '. Visitors receive the update automatically.';
			window.dispatchEvent(new Event('swara-settings-updated'));
		} catch (err) { setStatus = err instanceof Error ? err.message : 'Could not save settings.'; }
		finally { settingsBusy = false; }

	}

	let started = false;
	$effect(() => {
		if (started) return;
		started = true;
		const savedTok = sessionStorage.getItem('swara-admin-token');
		if (savedTok) {
			token = savedTok;
			signedInUser = sessionStorage.getItem('swara-admin-user') ?? 'titanium';
			signedInDisplay = sessionStorage.getItem('swara-admin-display') ?? signedInUser;
			signedInRole = sessionStorage.getItem('swara-admin-role') ?? 'reader';
			author = signedInDisplay;
			bAuthor = signedInDisplay;
			void loadAll(true).catch(() => { loginError = "Could not load admin data. Please refresh."; });
		}
	});
</script>

<svelte:head>
	<title>Admin Console — Swara Studio</title>
</svelte:head>

<main class="admin-wrap">
	<div class="top-row">
		<div>
			<h1>Swara Studio Admin Console</h1>
			<p class="muted">Control your blog, help center, inbox, user accounts, and site-wide banner from one place.</p>
		</div>
		<div class="btn-row">
			<a class="btn btn-ghost link-btn" href={`${base}/blog/`}>View Blog</a>
			<a class="btn btn-ghost link-btn" href={`${base}/help/`}>View Help Center</a>
		</div>
	</div>

	{#if blockedMemberEmail && !token}
		<section class="card denied-card" role="alert">
			<h2>403 — Access Denied</h2>
			<p>
				Your account (<code>{blockedMemberEmail}</code>) is a regular <strong>member</strong> account and does not have permission to access the Swara Studio Admin Console.
			</p>
			<p class="muted">
				Only authorized owner/staff accounts can sign in here. This attempt is blocked by server-side role enforcement.
			</p>
			<div class="btn-row">
				<a class="btn btn-primary link-btn" href={`${base}/`}>Return to Home</a>
				<button type="button" class="btn btn-ghost" onclick={() => (blockedMemberEmail = '')}>Sign in as Owner/Staff</button>
			</div>
		</section>
	{:else if !token}
		<section class="card login-card">
			<h2>Sign In</h2>
			<form class="form" onsubmit={login}>
				<label class="field"><span>Username</span><input type="text" required bind:value={loginUser} autocomplete="username" /></label>
				<label class="field"><span>Password</span><input type="password" required bind:value={loginPass} autocomplete="current-password" /></label>
				<button type="submit" class="btn btn-primary">Sign In</button>
				{#if loginError}<p class="err" role="alert">{loginError}</p>{/if}
			</form>
		</section>
	{:else}
		<div class="signed-bar">
			<span>Signed in as <strong>{signedInDisplay}</strong> (<code>{signedInUser}</code> • <code>{signedInRole}</code>)</span>
			<button type="button" class="btn btn-ghost" onclick={() => void logout()}>Log Out</button>
		</div>

		<div class="tabs-bar">
			<button type="button" class={['tab-btn', activeTab === 'overview' && 'active']} onclick={() => (activeTab = 'overview')}>Overview</button>
			<button type="button" class={['tab-btn', activeTab === 'blog' && 'active']} onclick={() => (activeTab = 'blog')}>Blog ({blogPosts.length})</button>
			<button type="button" class={['tab-btn', activeTab === 'articles' && 'active']} onclick={() => (activeTab = 'articles')}>Help Articles ({articles.length})</button>
			{#if signedInRole === 'owner'}
				<button type="button" class={['tab-btn', activeTab === 'inbox' && 'active']} onclick={() => (activeTab = 'inbox')}>Inbox ({reports.length + contacts.length})</button>
				<button type="button" class={['tab-btn', activeTab === 'crm' && 'active']} onclick={() => (activeTab = 'crm')}>CRM &amp; Email</button>
				<button type="button" class={['tab-btn', activeTab === 'users' && 'active']} onclick={() => (activeTab = 'users')}>Users ({users.length})</button>
				<button type="button" class={['tab-btn', activeTab === 'settings' && 'active']} onclick={() => (activeTab = 'settings')}>Site Settings</button>
			{/if}
		</div>

		{#if activeTab === 'overview'}
			<section class="stats-grid">
				<div class="stat-card"><strong>{stats.total_blog_posts}</strong><span>Blog Posts</span></div>
				<div class="stat-card"><strong>{stats.total_articles}</strong><span>Help Articles</span></div>
				<div class="stat-card"><strong>{stats.total_reports}</strong><span>DMCA / Reports</span></div>
				<div class="stat-card"><strong>{stats.total_contacts}</strong><span>Contact Messages</span></div>
				<div class="stat-card"><strong>{stats.total_users}</strong><span>User Accounts</span></div>
			</section>
		{/if}

		{#if activeTab === 'blog'}
			{#if signedInRole === 'owner' || signedInRole === 'writer'}
				<section class="card">
					<div class="card-head">
						<h2>{bSlug ? `Edit Post (${bSlug})` : 'Publish New Blog Post'}</h2>
						<button type="button" class="btn btn-ghost" onclick={() => { bSlug = ''; bTitle = ''; bExcerpt = ''; bBody = ''; bFeatured = false; bStatus = ''; }}>New Blank</button>
					</div>
					<form class="form" onsubmit={saveBlog}>
						<div class="grid-2">
							<label class="field"><span>Title</span><input type="text" required bind:value={bTitle} placeholder="Release notes or announcement title" /></label>
							<label class="field">
								<span>Tag</span>
								<select bind:value={bTag}>
									<option>Announcement</option>
									<option>Release</option>
									<option>Update</option>
									<option>Guide</option>
									<option>Accessibility</option>
								</select>
							</label>
						</div>
						<div class="grid-2">
							<label class="field"><span>Author</span><input type="text" required bind:value={bAuthor} /></label>
							<label class="field"><span>Slug (optional)</span><input type="text" bind:value={bSlug} /></label>
						</div>
						<label class="field"><span>Excerpt</span><input type="text" bind:value={bExcerpt} placeholder="Short summary shown on blog cards" /></label>
						<label class="field"><span>Body (supports ## headings, **bold**, lists, quotes, links)</span><textarea rows="9" required minlength="10" bind:value={bBody}></textarea></label>
						<label class="check"><input type="checkbox" bind:checked={bFeatured} /> <span>Feature this post at the top of the Blog page</span></label>
						<button type="submit" class="btn btn-primary">Publish Blog Post</button>
						{#if bStatus}<p class="ok" role="status">{bStatus}</p>{/if}
					</form>
				</section>
			{/if}

			<section class="card">
				<h2>Published Blog Posts ({blogPosts.length})</h2>
				<ul class="manage-list">
					{#each blogPosts as p (p.slug)}
						<li>
							<div>
								<strong>{p.title}</strong>
								<small>{p.tag}{p.featured ? ' • Featured' : ''} • {p.author} • {p.published_at}</small>
							</div>
							<div class="btn-row">
								<a class="btn btn-tiny link-btn" href={`${base}/blog/post/?slug=${encodeURIComponent(p.slug)}`}>View</a>
								{#if signedInRole === 'owner' || signedInRole === 'writer'}
									<button type="button" class="btn btn-tiny" onclick={() => editBlog(p)}>Edit</button>
									<button type="button" class="btn btn-tiny" onclick={() => void deleteBlog(p.slug)}>Delete</button>
								{/if}
							</div>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if activeTab === 'articles'}
			{#if signedInRole === 'owner' || signedInRole === 'writer'}
				<section class="card">
					<div class="card-head">
						<h2>{slug ? `Edit Help Article (${slug})` : 'Publish Help Article'}</h2>
						<button type="button" class="btn btn-ghost" onclick={() => { slug = ''; title = ''; summary = ''; body = ''; status = ''; }}>New Blank</button>
					</div>
					<form class="form" onsubmit={saveArticle}>
						<div class="grid-2">
							<label class="field"><span>Title</span><input type="text" required bind:value={title} /></label>
							<label class="field">
								<span>Category</span>
								<select bind:value={category}>
									<option>Basics</option><option>Notation</option><option>Studio</option><option>Accessibility</option><option>Policies</option><option>Tips</option>
								</select>
							</label>
						</div>
						<div class="grid-2">
							<label class="field"><span>Author</span><input type="text" required bind:value={author} /></label>
							<label class="field"><span>Slug (optional)</span><input type="text" bind:value={slug} /></label>
						</div>
						<label class="field"><span>Summary</span><input type="text" bind:value={summary} /></label>
						<label class="field"><span>Article Body</span><textarea rows="9" required minlength="10" bind:value={body}></textarea></label>
						<button type="submit" class="btn btn-primary">Publish Article</button>
						{#if status}<p class="ok" role="status">{status}</p>{/if}
					</form>
				</section>
			{/if}

			<section class="card">
				<h2>Help Articles ({articles.length})</h2>
				<ul class="manage-list">
					{#each articles as a (a.slug)}
						<li>
							<div><strong>{a.title}</strong><small>{a.category} • {a.author} • {a.updated_at}</small></div>
							<div class="btn-row">
								<a class="btn btn-tiny link-btn" href={`${base}/help/article/?slug=${encodeURIComponent(a.slug)}`}>Read</a>
								{#if signedInRole === 'owner' || signedInRole === 'writer'}
									<button type="button" class="btn btn-tiny" onclick={() => editArticle(a)}>Edit</button>
									<button type="button" class="btn btn-tiny" onclick={() => void deleteArticle(a.slug)}>Delete</button>
								{/if}
							</div>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if activeTab === 'crm' && (signedInRole === 'owner' || signedInRole === 'writer')}
			<AdminCrm {token} role={signedInRole} />
		{/if}

		{#if activeTab === 'inbox' && signedInRole === 'owner'}
			<section class="card">
				<h2>DMCA &amp; Issue Reports ({reports.length})</h2>
				{#if reports.length === 0}
					<p class="muted">No reports submitted yet.</p>
				{:else}
					<ul class="manage-list">
						{#each reports as r (r.id)}
							<li>
								<div>
									<strong>{r.kind.toUpperCase()}: {r.target_ref}</strong>
									<small>{r.reporter_name} ({r.reporter_email}) • Status: <code>{r.status}</code></small>
									<small>{r.details}</small>
								</div>
								<div class="btn-row">
									<button type="button" class="btn btn-tiny" onclick={() => void setReportState(r.id, 'reviewing')}>Reviewing</button>
									<button type="button" class="btn btn-tiny" onclick={() => void setReportState(r.id, 'resolved')}>Resolved</button>
								</div>
							</li>
						{/each}
					</ul>
				{/if}
			</section>

			<section class="card">
				<h2>Contact Messages ({contacts.length})</h2>
				{#if contacts.length === 0}
					<p class="muted">No messages received yet.</p>
				{:else}
					<ul class="manage-list">
						{#each contacts as c (c.id)}
							<li>
								<div>
									<strong>{c.subject}</strong>
									<small>{c.name} ({c.email}) • Status: <code>{c.status}</code></small>
									<small>{c.message}</small>
								</div>
								<div class="btn-row">
									<button type="button" class="btn btn-tiny" onclick={() => void setContactState(c.id, 'replied')}>Replied</button>
									<button type="button" class="btn btn-tiny" onclick={() => void setContactState(c.id, 'archived')}>Archive</button>
								</div>
							</li>
						{/each}
					</ul>
				{/if}
			</section>
		{/if}

		{#if activeTab === 'users' && signedInRole === 'owner'}
			<section class="card">
				<h2>Invite Writer or Reader</h2>
				<form class="form" onsubmit={createUser}>
					<div class="grid-3">
						<label class="field"><span>Username</span><input type="text" required bind:value={newUsername} placeholder="e.g. aarav" /></label>
						<label class="field"><span>Display Name</span><input type="text" required bind:value={newDisplayName} placeholder="e.g. Aarav Sharma" /></label>
						<label class="field"><span>Role</span><select bind:value={newRole}><option value="writer">Writer (Read &amp; Write)</option><option value="reader">Reader (Read Only)</option></select></label>
					</div>
					<button type="submit" class="btn btn-primary">Create Account &amp; Generate Link</button>
				</form>
				{#if userStatus}<p class="ok" role="status">{userStatus}</p>{/if}
				{#if inviteLink}<input type="text" readonly value={inviteLink} class="invite-input" onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} />{/if}
			</section>

			<section class="card">
				<h2>Accounts ({users.length})</h2>
				<ul class="manage-list">
					{#each users as u (u.username)}
						<li>
							<div><strong>{u.display_name}</strong><small><code>{u.username}</code> • <code>{u.role}</code> • {u.has_password ? 'Active' : u.setup_pending ? 'Setup pending' : 'No password'}</small></div>
							<div class="btn-row">
								{#if u.username !== signedInUser}<button type="button" class="btn btn-tiny" onclick={() => void resetLink(u.username)}>New Setup Link</button>{/if}
								{#if u.username !== 'titanium'}<button type="button" class="btn btn-tiny" onclick={() => void removeUser(u.username)}>Delete</button>{/if}
							</div>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if activeTab === 'settings' && signedInRole === 'owner'}
			<section class="card">
				<h2>Site availability and announcements</h2>
				<p role="status">Current public status: <strong>{savedMode}</strong></p>
				<form class="form" onsubmit={saveSettings}>
					<label class="field">
						<span>Public website status</span>
						<select bind:value={setMode}><option value="online">Online</option><option value="maintenance">Maintenance mode</option><option value="offline">Offline</option></select>
					</label>
					<label class="field">
						<span>Maintenance or offline announcement</span>
						<textarea rows="3" maxlength="2000" bind:value={setMaintenance}></textarea>
					</label>
					<label class="field">
						<span>Top Announcement Banner (leave empty to hide)</span>
						<input type="text" bind:value={setBanner} placeholder="e.g. New December Update is live — read our blog!" />
					</label>
					<label class="field">
						<span>Contact / DMCA Email</span>
						<input type="email" bind:value={setEmail} />
					</label>
					<label class="field">
						<span>Site Tagline</span>
						<input type="text" bind:value={setTagline} />
					</label>
					<button type="submit" class="btn btn-primary" disabled={settingsBusy}>{settingsBusy ? 'Saving...' : 'Save Settings'}</button>
					{#if setStatus}<p class="ok" role="status">{setStatus}</p>{/if}
				</form>
			</section>
		{/if}
	{/if}
</main>

<style>
	.admin-wrap { max-width: 1080px; width: 100%; margin: 0 auto; padding: 2rem 1.25rem 3.5rem; display: flex; flex-direction: column; gap: 1.25rem; }
	.top-row, .signed-bar, .card-head { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 0.75rem; }
	.tabs-bar { display: flex; flex-wrap: wrap; gap: 0.45rem; }
	.tab-btn { min-height: 44px; padding: 0.45rem 1.05rem; border-radius: 999px; border: 1px solid var(--border); background: var(--bg-elev); color: var(--text-muted); font: inherit; font-weight: 700; cursor: pointer; }
	.tab-btn.active { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
	.stats-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 0.85rem; }
	.stat-card { background: var(--bg-elev); border: 1px solid var(--border); border-radius: 14px; padding: 1.25rem; display: flex; flex-direction: column; gap: 0.25rem; }
	.stat-card strong { font-size: 1.85rem; color: var(--accent); }
	.stat-card span { font-size: 0.86rem; color: var(--text-muted); }
	h1 { margin: 0 0 0.25rem; font-size: 1.85rem; }
	h2 { margin: 0; font-size: 1.2rem; }
	.card { background: var(--bg-elev); border: 1px solid var(--border); border-radius: 16px; padding: 1.5rem; display: flex; flex-direction: column; gap: 1rem; }
	.login-card { max-width: 440px; }
	.form { display: flex; flex-direction: column; gap: 0.85rem; }
	.grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; }
	.grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 0.75rem; }
	@media (max-width: 720px) { .grid-2, .grid-3 { grid-template-columns: 1fr; } }
	.field { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.88rem; }
	.field input, .invite-input { background: var(--bg-input); color: var(--text); border: 1px solid var(--border); border-radius: 8px; padding: 0.55rem 0.7rem; min-height: 44px; font: inherit; width: 100%; }
	.invite-input { font-family: ui-monospace, monospace; font-size: 0.82rem; }
	.check { display: inline-flex; align-items: center; gap: 0.5rem; min-height: 44px; }
	.check input { width: 20px; height: 20px; accent-color: var(--accent); }
	.btn-row { display: flex; flex-wrap: wrap; gap: 0.45rem; }
	.manage-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.65rem; }
	.manage-list li { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 0.6rem; padding: 0.8rem 0.95rem; background: var(--bg-input); border: 1px solid var(--border); border-radius: 10px; }
	.manage-list small { display: block; color: var(--text-muted); font-size: 0.8rem; }
	.link-btn { display: inline-flex; align-items: center; text-decoration: none; }
	.muted { color: var(--text-muted); margin: 0; }
	.ok { margin: 0; color: var(--secondary); font-weight: 600; }
	.err { margin: 0; color: #ff6b6b; font-weight: 600; }
</style>
