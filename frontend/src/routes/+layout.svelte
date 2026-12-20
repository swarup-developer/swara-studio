<script lang="ts">
	import { base } from '$app/paths';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { fetchAuthStatus, logoutCurrentUser, type AuthUser } from '$lib/auth';
	import '../app.css';

	let { children } = $props();

	let hydrated = $state(false);
	let theme = $state<'dark' | 'high-contrast' | 'light'>('dark');
	let scale = $state<'100' | '125' | '150'>('100');
	let menuOpen = $state(false);
	let menuWrap: HTMLElement | undefined = $state();
	let profileMenuOpen = $state(false);
	let profileMenuWrap: HTMLElement | undefined = $state();
	let siteBanner = $state('');
	let siteTagline = $state('Play, Learn, Create');
	let siteMode = $state('online');
	let maintenanceMessage = $state('');
	let siteChecked = $state(false);
	let statusUnavailable = $state(false);
	let statusRequest = 0;
	let bannerDismissed = $state(false);
	let currentUser = $state<AuthUser | null>(null);
	let authChecked = $state(false);
	let authTransientError = $state(false);
	let deferredInstall: (Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: string }> }) | null = $state(null);

	async function installApp() {
		if (!deferredInstall) return;
		await deferredInstall.prompt();
		await deferredInstall.userChoice;
		deferredInstall = null;
	}

	const isAdminPage = $derived(page.url.pathname.startsWith(`${base}/admin`));
	const isLoginPage = $derived(page.url.pathname.startsWith(`${base}/login`));
	const isProtectedAppPage = $derived(
		page.url.pathname.startsWith(`${base}/studio`) ||
			page.url.pathname.startsWith(`${base}/tools/lyrics`) ||
			page.url.pathname.startsWith(`${base}/tools/tuner`) ||
			page.url.pathname.startsWith(`${base}/tools/beats`) ||
			page.url.pathname.startsWith(`${base}/tools/midi-extractor`) ||
			page.url.pathname.startsWith(`${base}/downloads`) ||
			page.url.pathname.startsWith(`${base}/settings`) ||
			page.url.pathname.startsWith(`${base}/profile`)
	);
	const isPublicAuthPage = $derived(!isProtectedAppPage);
	const isRecoveryPage = $derived(isAdminPage || isLoginPage || page.url.pathname.startsWith(`${base}/help/setup`));
	const blocked = $derived(!isRecoveryPage && siteMode !== 'online');
	const authRequired = $derived(isProtectedAppPage && authChecked && !authTransientError && !currentUser);

	let authRequest = 0;
	async function refreshAuth() {
		const request = ++authRequest;
		const { user, transientError } = await fetchAuthStatus();
		if (request !== authRequest) return;
		currentUser = user;
		authTransientError = transientError;
		authChecked = true;
	}

	async function handleSignOut() {
		menuOpen = false;
		profileMenuOpen = false;
		const ok = await logoutCurrentUser();
		if (!ok) {
			alert('Could not sign out cleanly. Please check your connection and try again.');
			return;
		}
		currentUser = null;
		await goto(`${base}/login/`, { replaceState: true });
	}

	$effect(() => {
		if (authRequired && typeof location !== 'undefined') {
			try {
				if (page.url.hash) {
					sessionStorage.setItem('swara-pending-hash', page.url.hash);
				}
			} catch {
				// ignore storage errors
			}
			const next = encodeURIComponent(page.url.pathname + page.url.search);
			void goto(`${base}/login/?next=${next}`, { replaceState: true });
		}
	});

	async function refreshSiteStatus() {
		const request = ++statusRequest;
		try {
			const res = await fetch(`${base}/api/site-settings`, { cache: 'no-store', signal: AbortSignal.timeout(8000) });
			if (!res.ok) throw new Error('Status unavailable');
			const d = await res.json();
			if (request !== statusRequest) return;
			if (siteBanner !== (d.site_banner ?? '')) bannerDismissed = false;
			siteBanner = d.site_banner ?? '';
			siteTagline = d.site_tagline ?? 'Play, Learn, Create';
			siteMode = d.site_mode ?? 'online';
			maintenanceMessage = d.maintenance_message ?? '';
			statusUnavailable = false;
		} catch { if (request === statusRequest) statusUnavailable = true; }
		finally { if (request === statusRequest) siteChecked = true; }
	}

	const menuItems = $derived([
		{ href: `${base}/`, label: 'Home' },
		{ href: `${base}/tools/`, label: 'Tools' },
		{ href: `${base}/studio/`, label: 'Live Studio' },
		{ href: `${base}/tools/lyrics/`, label: 'Lyrics Finder' },
		{ href: `${base}/profile/`, label: 'My Profile' },
		{ href: `${base}/downloads/`, label: 'Download Center' },
		{ href: `${base}/settings/`, label: 'Settings' },
		{ href: `${base}/blog/`, label: 'Blog & Updates' },
		{ href: `${base}/help/`, label: 'Help Center' },
		{ href: `${base}/onboarding/`, label: 'Quick Guide' },
		{ href: `${base}/accessibility/`, label: 'Accessibility' },
		{ href: `${base}/contact/`, label: 'Contact Us' },
		{ href: `${base}/privacy/`, label: 'Privacy Policy' },
		{ href: `${base}/terms/`, label: 'Terms & DMCA' },
		...(currentUser && (currentUser.role === 'owner' || currentUser.role === 'writer' || currentUser.role === 'reader')
			? [{ href: `${base}/admin/`, label: 'Admin Console' }]
			: [])
	]);

	function isActive(href: string): boolean {
		const path = page.url.pathname;
		if (href === `${base}/`) return path === `${base}/` || path === base;
		return path.startsWith(href);
	}

	$effect(() => {
		if (!hydrated || typeof document === 'undefined') return;
		document.documentElement.dataset.theme = theme;
		document.documentElement.dataset.scale = scale;
		try {
			localStorage.setItem('swara-theme', theme);
			localStorage.setItem('swara-scale', scale);
		} catch { /* Preferences still apply for this page. */ }
	});

	let initDone = false;
	$effect(() => {
		if (!initDone) {
			initDone = true;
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
				// ignore storage errors
			}
			document.documentElement.dataset.theme = theme;
			document.documentElement.dataset.scale = scale;
			hydrated = true;

			if ('serviceWorker' in navigator) {
				navigator.serviceWorker.register(`${base}/sw.js`, { scope: `${base}/` }).catch(() => {});
			}

		}

		void refreshSiteStatus();
		void refreshAuth();
		const statusPoll = setInterval(refreshSiteStatus, 10000);
		window.addEventListener('swara-settings-updated', refreshSiteStatus);
		window.addEventListener('swara-auth-changed', refreshAuth);
		window.addEventListener('storage', refreshAuth);
		const onBeforeInstall = (e: Event) => {
			e.preventDefault();
			deferredInstall = e as typeof deferredInstall;
		};
		const onDocClick = (e: MouseEvent) => {
			if (menuOpen && menuWrap && !menuWrap.contains(e.target as Node)) {
				menuOpen = false;
			}
			if (profileMenuOpen && profileMenuWrap && !profileMenuWrap.contains(e.target as Node)) {
				profileMenuOpen = false;
			}
		};
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape') {
				if (menuOpen) menuOpen = false;
				if (profileMenuOpen) profileMenuOpen = false;
			}
		};
		window.addEventListener('beforeinstallprompt', onBeforeInstall);
		document.addEventListener('click', onDocClick);
		document.addEventListener('keydown', onKey);
		return () => {
			clearInterval(statusPoll);
			window.removeEventListener('swara-settings-updated', refreshSiteStatus);
			window.removeEventListener('swara-auth-changed', refreshAuth);
			window.removeEventListener('storage', refreshAuth);
			window.removeEventListener('beforeinstallprompt', onBeforeInstall);
			document.removeEventListener('click', onDocClick);
			document.removeEventListener('keydown', onKey);
		};
	});
</script>

<a href="#main-content" class="skip-link">Skip to main content</a>

{#if !isLoginPage && !isAdminPage && siteBanner && !bannerDismissed}
	<div class="site-banner" role="status">
		<span>{siteBanner}</span>
		<button type="button" class="banner-close" aria-label="Dismiss announcement" onclick={() => (bannerDismissed = true)}>
			<svg width="14" height="14" viewBox="0 0 14 14" fill="none" aria-hidden="true">
				<path d="M3 3l8 8M11 3l-8 8" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />
			</svg>
		</button>
	</div>
{/if}

{#if !isAdminPage && !isLoginPage && !blocked}
<header class="site-header">
	<div class="header-inner">
		<a class="brand" href={`${base}/`} aria-label="Swara Studio home">
			<svg class="brand-mark" width="24" height="24" viewBox="0 0 24 24" fill="none" aria-hidden="true">
				<path d="M9 18V5l12-2v13" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
				<circle cx="6" cy="18" r="3" fill="currentColor" />
				<circle cx="18" cy="16" r="3" fill="currentColor" />
			</svg>
			<span class="brand-text">
				<strong>Swara Studio</strong>
				<small>{siteTagline}</small>
			</span>
		</a>

		<div class="header-actions">
			{#if deferredInstall}
				<button type="button" class="btn btn-secondary" onclick={() => void installApp()}>
					Install App
				</button>
			{/if}
			<a class="btn btn-primary studio-cta" href={`${base}/tools/`}>Tools</a>

			{#if !currentUser && authChecked}
				<a class="btn btn-secondary" href={`${base}/login/`}>Sign In</a>
			{:else if currentUser}
				<div class="menu-wrap" bind:this={profileMenuWrap}>
					<button
						type="button"
						class="btn profile-btn"
						aria-expanded={profileMenuOpen}
						aria-controls="profile-submenu"
						aria-label={`Profile menu for ${currentUser.display_name}`}
						onclick={() => { profileMenuOpen = !profileMenuOpen; menuOpen = false; }}
					>
						<span class="profile-avatar" aria-hidden="true">{(currentUser.display_name || 'U').trim().charAt(0).toUpperCase()}</span>
						<span class="profile-label">Profile</span>
					</button>

					{#if profileMenuOpen}
						<nav id="profile-submenu" class="menu-dropdown profile-dropdown" aria-label="Profile submenu">
							<div class="profile-summary">
								<strong>{currentUser.display_name}</strong>
								<small>{currentUser.username}</small>
							</div>
							<ul>
								<li><a href={`${base}/profile/`} onclick={() => (profileMenuOpen = false)}>My Profile &amp; Password</a></li>
								<li><a href={`${base}/downloads/`} onclick={() => (profileMenuOpen = false)}>Download Center</a></li>
								<li><a href={`${base}/settings/`} onclick={() => (profileMenuOpen = false)}>Settings &amp; Storage</a></li>
								{#if currentUser.role === 'owner' || currentUser.role === 'writer' || currentUser.role === 'reader'}
									<li><a href={`${base}/admin/`} onclick={() => (profileMenuOpen = false)}>Admin Console</a></li>
								{/if}
							</ul>
							<button type="button" class="btn signout-btn" onclick={() => { profileMenuOpen = false; void handleSignOut(); }}>
								Sign Out
							</button>
						</nav>
					{/if}
				</div>
			{/if}

			<div class="menu-wrap" bind:this={menuWrap}>
				<button
					type="button"
					class="btn menu-btn"
					aria-expanded={menuOpen}
					aria-controls="site-menu"
					onclick={() => (menuOpen = !menuOpen)}
				>
					<svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
						<path d="M2 4h12M2 8h12M2 12h12" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />
					</svg>
					<span>Menu</span>
				</button>

				{#if menuOpen}
					<nav id="site-menu" class="menu-dropdown" aria-label="Site navigation">
						<ul>
							{#each menuItems as item (item.href)}
								<li>
									<a
										href={item.href}
										aria-current={isActive(item.href) ? 'page' : undefined}
										onclick={() => (menuOpen = false)}
									>
										{item.label}
									</a>
								</li>
							{/each}
						</ul>

						<div class="menu-settings" role="group" aria-label="Display settings">
							<label class="ctrl-field">
								<span>Theme</span>
								<select bind:value={theme}>
									<option value="dark">Dark Studio</option>
									<option value="high-contrast">High Contrast</option>
									<option value="light">Soft Light</option>
								</select>
							</label>
							<label class="ctrl-field">
								<span>Text Size</span>
								<select bind:value={scale}>
									<option value="100">100%</option>
									<option value="125">125%</option>
									<option value="150">150%</option>
								</select>
							</label>
							{#if currentUser}
								<button type="button" class="btn signout-btn" onclick={() => void handleSignOut()}>
									Sign Out ({currentUser.display_name})
								</button>
							{/if}
						</div>
					</nav>
				{/if}
			</div>
		</div>
	</div>
</header>
{/if}

<div id="main-content" class="page-wrap">
	{#if !siteChecked && !isRecoveryPage}
		<main class="availability"><h1>Swara Studio</h1><p role="status">Checking availability...</p></main>
	{:else if blocked}
		<main class="availability"><h1>{siteMode === 'maintenance' ? 'Scheduled maintenance' : 'Swara Studio is offline'}</h1><p role="status">{maintenanceMessage || 'Please check back shortly.'}</p><p>Availability updates automatically.</p><button class="btn" onclick={refreshSiteStatus}>Check again</button> <a href={`${base}/admin/`}>Admin sign in</a></main>
	{:else if !isPublicAuthPage && !authChecked}
		<main class="availability"><h1>Swara Studio</h1><p role="status">Checking session...</p></main>
	{:else if authRequired}
		<main class="availability">
			<h1>Sign in required</h1>
			<p role="status">Redirecting to sign in...</p>
			<a class="btn btn-primary" href={`${base}/login/`}>Go to Sign In</a>
		</main>
	{:else}
		{#if statusUnavailable && !isRecoveryPage}<p class="availability" role="status">Live site status is unavailable. Some online features may not work.</p>{/if}
		{@render children()}
	{/if}
</div>

{#if !isAdminPage && !isLoginPage && !blocked}
<footer class="site-footer">
	<div class="footer-grid">
		<div class="footer-brand">
			<div class="footer-logo">
				<svg class="brand-mark small" width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
					<path d="M9 18V5l12-2v13" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
					<circle cx="6" cy="18" r="3" fill="currentColor" />
					<circle cx="18" cy="16" r="3" fill="currentColor" />
				</svg>
				<strong>Swara Studio</strong>
			</div>
			<p>
				Turn written notes into expressive, lifelike music. Crafted to be welcoming and effortless
				for blind, low-vision, and sighted musicians everywhere.
			</p>
			<div class="footer-pills" aria-label="Platform highlights">
				<span>Installable App</span>
				<span>Local-First Privacy</span>
				<span>WCAG 2.2 Ready</span>
			</div>
		</div>

		<nav aria-label="Studio and learning links" class="footer-col">
			<h2>Studio &amp; Learning</h2>
			<ul>
				<li><a href={`${base}/`}>Home</a></li>
				<li><a href={`${base}/studio/`}>Live Studio</a></li>
				<li><a href={`${base}/downloads/`}>Download Center</a></li>
				<li><a href={`${base}/settings/`}>Settings</a></li>
				<li><a href={`${base}/onboarding/`}>Quick Guide</a></li>
				<li><a href={`${base}/help/`}>Help Center</a></li>
			</ul>
		</nav>

		<nav aria-label="Updates and support links" class="footer-col">
			<h2>Updates &amp; Support</h2>
			<ul>
				<li><a href={`${base}/blog/`}>Blog &amp; Announcements</a></li>
				<li><a href={`${base}/contact/`}>Contact Us</a></li>
				{#if currentUser && (currentUser.role === 'owner' || currentUser.role === 'writer' || currentUser.role === 'reader')}
					<li><a href={`${base}/admin/`}>Admin Console</a></li>
				{/if}
			</ul>
		</nav>

		<nav aria-label="Legal and accessibility links" class="footer-col">
			<h2>Trust &amp; Legal</h2>
			<ul>
				<li><a href={`${base}/accessibility/`}>Accessibility Statement</a></li>
				<li><a href={`${base}/privacy/`}>Privacy Policy</a></li>
				<li><a href={`${base}/terms/`}>Terms &amp; DMCA Report</a></li>
			</ul>
		</nav>
	</div>

	<div class="footer-bottom">
		<p>© 2026 Swara Studio. A client-side digital instrument and music-learning space.</p>
		<p>Users are responsible for the rights to any melody they input, save, or share.</p>
	</div>
</footer>
{/if}

<style>
	.availability { max-width: 720px; width: 100%; margin: 2rem auto; padding: 1.5rem; }
	.site-banner {
		background: var(--accent);
		color: var(--accent-ink);
		font-weight: 700;
		font-size: 0.88rem;
		padding: 0.5rem 1.25rem;
		display: flex;
		justify-content: center;
		align-items: center;
		gap: 0.75rem;
		text-align: center;
	}
	.banner-close {
		background: transparent;
		border: 0;
		color: inherit;
		font-weight: 800;
		cursor: pointer;
		padding: 0.15rem 0.4rem;
		font-size: 0.95rem;
	}
	.site-header {
		background: color-mix(in srgb, var(--bg-elev) 94%, transparent);
		backdrop-filter: blur(12px);
		border-bottom: 1px solid var(--border);
		position: sticky;
		top: 0;
		z-index: 50;
	}
	.header-inner {
		max-width: 1400px;
		margin: 0 auto;
		padding: 0.7rem 1.25rem;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
	}
	.brand {
		display: inline-flex;
		align-items: center;
		gap: 0.7rem;
		color: var(--text);
		text-decoration: none;
		min-height: 44px;
	}
	.brand-text strong {
		display: block;
		font-size: 1.12rem;
		line-height: 1.15;
	}
	.brand-text small {
		display: block;
		font-size: 0.73rem;
		color: var(--text-muted);
	}
	.brand-mark {
		width: 42px;
		height: 42px;
		display: grid;
		place-items: center;
		border-radius: 11px;
		background: linear-gradient(135deg, var(--accent), #e38c28);
		color: var(--accent-ink);
		font-size: 1.4rem;
		font-weight: 800;
	}
	.brand-mark.small {
		width: 34px;
		height: 34px;
		font-size: 1.1rem;
	}
	.header-actions {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}
	.studio-cta {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
	}
	.menu-wrap {
		position: relative;
	}
	.menu-btn {
		min-width: 100px;
	}
	.menu-dropdown {
		position: absolute;
		right: 0;
		top: calc(100% + 0.5rem);
		width: 280px;
		max-width: calc(100vw - 2rem);
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 0.75rem;
		box-shadow: 0 18px 44px rgba(0, 0, 0, 0.45);
		z-index: 60;
	}
	.menu-dropdown ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}
	.menu-dropdown a {
		display: flex;
		align-items: center;
		min-height: 44px;
		padding: 0.4rem 0.75rem;
		border-radius: 8px;
		color: var(--text);
		text-decoration: none;
		font-weight: 600;
		font-size: 0.92rem;
	}
	.menu-dropdown a:hover {
		background: var(--bg-input);
		color: var(--accent);
	}
	.menu-dropdown a[aria-current='page'] {
		background: var(--bg-input);
		color: var(--accent);
		border: 1px solid var(--accent);
	}
	.menu-settings {
		margin-top: 0.65rem;
		padding-top: 0.65rem;
		border-top: 1px solid var(--border);
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 0.5rem;
	}
	.ctrl-field {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		font-size: 0.76rem;
		color: var(--text-muted);
	}
	.ctrl-field select {
		width: 100%;
		min-height: 40px;
		padding: 0.25rem 0.4rem;
		font-size: 0.82rem;
	}
	.page-wrap {
		flex: 1;
		display: flex;
		flex-direction: column;
	}
	.site-footer {
		border-top: 1px solid var(--border);
		background: var(--bg-elev);
		padding: 2.25rem 1.25rem 1.5rem;
		color: var(--text-muted);
		font-size: 0.88rem;
	}
	.footer-grid {
		max-width: 1280px;
		margin: 0 auto 2rem;
		display: grid;
		grid-template-columns: minmax(250px, 1.8fr) repeat(3, minmax(145px, 1fr));
		gap: 1.75rem;
	}
	@media (max-width: 900px) {
		.footer-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
	@media (max-width: 560px) {
		.footer-grid {
			grid-template-columns: 1fr;
		}
	}
	.footer-pills {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		margin-top: 0.85rem;
	}
	.footer-pills span {
		font-size: 0.72rem;
		font-weight: 700;
		padding: 0.2rem 0.6rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--secondary);
	}
	.footer-logo {
		display: inline-flex;
		align-items: center;
		gap: 0.6rem;
		color: var(--text);
		font-size: 1.1rem;
		margin-bottom: 0.7rem;
	}
	.footer-brand p {
		margin: 0;
		max-width: 44ch;
		line-height: 1.55;
	}
	.footer-col h2 {
		margin: 0 0 0.75rem;
		font-size: 0.86rem;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--text);
	}
	.footer-col ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
	}
	.footer-col a {
		color: var(--text-muted);
		text-decoration: none;
		font-weight: 500;
	}
	.footer-col a:hover {
		color: var(--accent);
		text-decoration: underline;
	}
	.footer-bottom {
		max-width: 1280px;
		margin: 0 auto;
		padding-top: 1.2rem;
		border-top: 1px solid var(--border);
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0.5rem 1.5rem;
		font-size: 0.8rem;
	}
	.footer-bottom p {
		margin: 0;
	}
	.menu-btn {
		display: inline-flex;
		align-items: center;
		gap: 0.45rem;
	}
	.signout-btn {
		width: 100%;
		justify-content: center;
		margin-top: 0.35rem;
	}
	.profile-btn {
		display: inline-flex;
		align-items: center;
		gap: 0.45rem;
	}
	.profile-avatar {
		width: 22px;
		height: 22px;
		border-radius: 50%;
		background: var(--accent);
		color: #000;
		font-weight: 800;
		font-size: 0.78rem;
		display: inline-grid;
		place-items: center;
	}
	.profile-summary {
		padding: 0.5rem 0.65rem 0.65rem;
		border-bottom: 1px solid var(--border);
		margin-bottom: 0.35rem;
		display: flex;
		flex-direction: column;
		gap: 0.1rem;
	}
	.profile-summary small {
		color: var(--text-muted);
		font-size: 0.78rem;
		word-break: break-all;
	}
</style>
