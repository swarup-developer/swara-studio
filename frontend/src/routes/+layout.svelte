<script lang="ts">
	import { base } from '$app/paths';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { setContext } from 'svelte';
	import { AUTH_CHANGE_KEY, AUTH_TOKEN_KEY, fetchAuthStatus, logoutCurrentUser, type AuthUser } from '$lib/auth';
	import '../app.css';

	let { children } = $props();

	let hydrated = $state(false);
	let theme = $state<'dark' | 'high-contrast' | 'light'>('dark');
	let scale = $state<'100' | '125' | '150'>('100');
	let menuOpen = $state(false);
	let menuWrap: HTMLElement | undefined = $state();
	let menuButton: HTMLButtonElement | undefined = $state();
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

	const TIPS_OF_THE_DAY = [
		'Paste Hindi, Sargam, Western, or numbered notes in Studio — Swara detects them automatically.',
		'Add a colon after any note (like Sa:2 or C4:0.5) to control how long it holds.',
		'Wrap notes in brackets like [C3 G3 E4]:2 to play rich piano chords together.',
		'Switch to High Contrast theme in Settings for maximum readability.',
		'Use the Pitch Tuner in Tools to check vocal or instrument pitch in real time.',
		'Save Yamaha C5 recordings offline from the Download Center for instant loading.',
		'Include BPM: 96 in pasted song notes and Studio will set the tempo automatically.'
	];
	const dayOfYear = Math.floor((Date.now() - new Date(new Date().getFullYear(), 0, 0).getTime()) / 86_400_000);
	const tipOfTheDay = TIPS_OF_THE_DAY[Math.abs(dayOfYear) % TIPS_OF_THE_DAY.length];

	async function installApp() {
		if (!deferredInstall) return;
		await deferredInstall.prompt();
		await deferredInstall.userChoice;
		deferredInstall = null;
	}

	// The server enforces maintenance mode before serving public HTML.
	// Render the landing page immediately even while the settings request is pending.
	const isHomePage = $derived(page.route.id === '/');
	const isAdminPage = $derived(page.url.pathname.startsWith(`${base}/admin`));
	const isLoginPage = $derived(page.url.pathname.startsWith(`${base}/login`));
	const isSetupPage = $derived(page.url.pathname.startsWith(`${base}/help/setup`));
	const isRecoveryPage = $derived(isAdminPage || isLoginPage || isSetupPage);
	const isProtectedAppPage = $derived(!isHomePage && !isRecoveryPage);
	const isPublicAuthPage = $derived(!isProtectedAppPage);
	const blocked = $derived(!isRecoveryPage && siteMode !== 'online');
	const authRequired = $derived(isProtectedAppPage && authChecked && !authTransientError && !currentUser);

	let authRequest = 0;
	setContext('studio-account', () => currentUser?.username);
	setContext('studio-user', () => currentUser);
	function storageChanged(e: StorageEvent) {
		if (!e.key || e.key === AUTH_CHANGE_KEY || e.key === AUTH_TOKEN_KEY) {
			currentUser = null;
			authChecked = false;
			void refreshAuth();
		}
	}

	async function refreshAuth() {
		const request = ++authRequest;
		const { user, transientError } = await fetchAuthStatus();
		if (request !== authRequest) return;
		if (!transientError) currentUser = user;
		authTransientError = transientError;
		authChecked = true;
	}

	async function handleSignOut() {
		menuOpen = false;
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
				} else sessionStorage.removeItem('swara-pending-hash');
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
		{ href: `${base}/tools/lyrics/`, label: 'Lyrics Finder' },
		...(currentUser ? [{ href: `${base}/profile/`, label: 'My Profile & Password' }] : []),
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
		return path.startsWith(href) && !menuItems.some(item => item.href.length > href.length && path.startsWith(item.href));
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
		const sessionChanged = () => {
			if (!currentUser) authChecked = false;
			void refreshAuth();
		};
		window.addEventListener('swara-auth-changed', sessionChanged);
		const appearanceChanged = () => {
			try {
				const savedTheme = localStorage.getItem('swara-theme');
				const savedScale = localStorage.getItem('swara-scale');
				if (savedTheme === 'dark' || savedTheme === 'high-contrast' || savedTheme === 'light') theme = savedTheme;
				if (savedScale === '100' || savedScale === '125' || savedScale === '150') scale = savedScale;
			} catch { /* ignore storage errors */ }
		};
		window.addEventListener('swara-appearance-changed', appearanceChanged);
		window.addEventListener('storage', storageChanged);
		window.addEventListener('focus', refreshAuth);
		const onBeforeInstall = (e: Event) => {
			e.preventDefault();
			deferredInstall = e as typeof deferredInstall;
		};
		const onDocClick = (e: Event) => {
			if (menuOpen && menuWrap && !menuWrap.contains(e.target as Node)) {
				menuOpen = false;
			}
		};
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape' && menuOpen) {
				if (e.target instanceof HTMLSelectElement) { e.stopPropagation(); return; }
				e.preventDefault();
				e.stopPropagation();
				menuOpen = false;
				menuButton?.focus();
			}
		};
		window.addEventListener('beforeinstallprompt', onBeforeInstall);
		document.addEventListener('click', onDocClick);
		document.addEventListener('keydown', onKey, true);
		document.addEventListener('focusin', onDocClick);
		return () => {
			clearInterval(statusPoll);
			window.removeEventListener('swara-settings-updated', refreshSiteStatus);
			window.removeEventListener('swara-auth-changed', sessionChanged);
			window.removeEventListener('swara-appearance-changed', appearanceChanged);
			window.removeEventListener('storage', storageChanged);
			window.removeEventListener('focus', refreshAuth);
			window.removeEventListener('beforeinstallprompt', onBeforeInstall);
			document.removeEventListener('click', onDocClick);
			document.removeEventListener('keydown', onKey, true);
			document.removeEventListener('focusin', onDocClick);
		};
	});
</script>

<nav class="skip-links" aria-label="Skip links">
	{#if !isLoginPage && !isAdminPage && !blocked}
		<a href="#site-header" class="skip-link">Skip to header</a>
	{/if}
	<a href="#main-content" class="skip-link">Skip to main content</a>
</nav>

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
<header class="site-header" id="site-header" tabindex="-1">
	<div class="header-inner">
		<a class="brand" href={`${base}/`} aria-label="Swara Studio home">
			<img class="brand-logo" src={`${base}/logo-192.png`} alt="" width="40" height="40" />
			<span class="brand-text">
				<strong>Swara Studio</strong>
				<small>{siteTagline}</small>
			</span>
		</a>

		<div class="header-actions">
			<div class="menu-wrap" bind:this={menuWrap}>
			<button
				type="button"
				class="btn menu-btn"
				bind:this={menuButton}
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
					{#if currentUser}
						<div class="identity">Signed in as {currentUser.display_name}</div>
					{/if}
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

					<div class="menu-actions">
						<a class="btn" href={`${base}/settings/`} onclick={() => (menuOpen = false)}>Theme &amp; Text Size in Settings</a>
						{#if deferredInstall}
							<button type="button" class="btn" onclick={() => void installApp()}>Install App</button>
						{/if}
						{#if currentUser}
							<button type="button" class="btn signout-btn" onclick={() => void handleSignOut()}>
								Sign Out ({currentUser.display_name})
							</button>
						{:else}
							<a class="btn" href={`${base}/login/`} onclick={() => (menuOpen = false)}>Sign In</a>
							<a class="btn btn-primary menu-account-btn" href={`${base}/login/?mode=register`} onclick={() => (menuOpen = false)}>Create Account</a>
						{/if}
					</div>
				</nav>
			{/if}
			</div>
		</div>
	</div>
	<div class="tip-bar" role="note" aria-label="Tip of the day">
		<span class="tip-label">Tip of the Day</span>
		<span class="tip-text">{tipOfTheDay}</span>
	</div>
</header>
{/if}

<div id="main-content" class="page-wrap" tabindex="-1">
	{#if !siteChecked && !isRecoveryPage && !isHomePage}
		<main class="availability"><h1>Swara Studio</h1><p role="status">Checking availability...</p></main>
	{:else if blocked}
		<main class="availability"><h1>{siteMode === 'maintenance' ? 'Scheduled maintenance' : 'Swara Studio is offline'}</h1><p role="status">{maintenanceMessage || 'Please check back shortly.'}</p><p>Availability updates automatically.</p><button class="btn" onclick={refreshSiteStatus}>Check again</button> <a href={`${base}/admin/`}>Admin sign in</a></main>
	{:else if !isPublicAuthPage && !authChecked}
		<main class="availability"><h1>Swara Studio</h1><p role="status">Checking session...</p></main>
	{:else if !isPublicAuthPage && !currentUser && authTransientError}
		<main class="availability"><p role="alert">Could not verify your session.</p><button class="btn" onclick={refreshAuth}>Retry</button></main>
	{:else if authRequired}
		<main class="availability">
			<h1>Sign in required</h1>
			<p role="status">Redirecting to sign in...</p>
			<a class="btn btn-primary" href={`${base}/login/`}>Go to Sign In</a>
		</main>
	{:else}
		{#if statusUnavailable && !isRecoveryPage}<p class="availability" role="status">Live site status is unavailable. Some online features may not work.</p>{/if}
		{#key isProtectedAppPage ? currentUser?.username : null}
			{@render children()}
		{/key}
	{/if}
</div>

{#if !isAdminPage && !isLoginPage && !blocked}
<footer class="site-footer">
	<nav aria-label="Footer">
		<div>
			<a href={`${base}/blog/`}>Blog & Updates</a>
			<a href={`${base}/onboarding/`}>Quick Guide</a>
			<a href={`${base}/help/`}>Help Center</a>
			<a href={`${base}/contact/`}>Contact Us</a>
		</div>
		<div>
			<a href={`${base}/accessibility/`}>Accessibility</a>
			<a href={`${base}/privacy/`}>Privacy Policy</a>
			<a href={`${base}/terms/`}>Terms & DMCA</a>
		</div>
	</nav>
	<small>© 2026 Swara Studio. All rights reserved.</small>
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
	.tip-bar {
		border-top: 1px solid var(--border);
		background: color-mix(in srgb, var(--bg) 72%, var(--bg-elev));
		padding: 0.4rem 1.25rem;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		font-size: 0.84rem;
		color: var(--text-muted);
		text-align: center;
	}
	.tip-label {
		font-size: 0.7rem;
		font-weight: 800;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		padding: 0.14rem 0.5rem;
		border-radius: 999px;
		background: color-mix(in srgb, var(--accent) 18%, transparent);
		color: var(--accent-strong);
		border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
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
	.brand-logo {
		width: 40px;
		height: 40px;
		border-radius: 10px;
		object-fit: cover;
		flex-shrink: 0;
		border: 1px solid var(--border);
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
		width: min(20rem, calc(100vw - 2.5rem));
		max-height: calc(100dvh - 7rem);
		overflow-y: auto;
		overscroll-behavior: contain;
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
	.header-actions {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}
	.menu-actions {
		margin-top: 0.65rem;
		padding-top: 0.65rem;
		border-top: 1px solid var(--border);
		display: grid;
		grid-template-columns: 1fr;
		gap: 0.5rem;
	}
	.menu-actions a.btn {
		display: inline-flex;
		align-items: center;
		text-decoration: none;
		font-size: 0.84rem;
	}
	.page-wrap {
		flex: 1;
		display: flex;
		flex-direction: column;
	}
	.site-footer {
		background: var(--bg-elev);
		color: var(--text-muted);
		border-top: 1px solid var(--border);
		font-size: .9rem;
	}
	.site-footer nav, .site-footer small {
		display: flex;
		max-width: 1400px;
		margin: auto;
		padding: .5rem 1.25rem;
	}
	.site-footer nav { justify-content: space-between; flex-wrap: wrap; column-gap: 2rem; }
	.site-footer div { display: flex; flex-wrap: wrap; column-gap: 1.5rem; }
	.site-footer a { display: inline-flex; align-items: center; min-height: 44px; color: inherit; text-decoration: none; }
	.site-footer a:hover, .site-footer a:focus-visible { color: var(--text); text-decoration: underline; }
	.site-footer small { border-top: 1px solid var(--border); text-align: center; font-size: .82rem; padding-block: .85rem; }
	@media (max-width: 56rem) {
		.site-footer nav, .site-footer div, .site-footer small { justify-content: center; }
		.site-footer div { column-gap: 1rem; }
	}
	.menu-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.45rem;
	}
	.menu-btn[aria-expanded='true'] { border-color: var(--accent); }
	.identity { padding: 0.5rem 0.75rem; color: var(--text-muted); overflow-wrap: anywhere; }
	.brand-text { overflow-wrap: anywhere; }
	.menu-dropdown a, .signout-btn { overflow-wrap: anywhere; }
	.menu-dropdown a.menu-account-btn {
		justify-content: center;
		text-align: center;
		text-decoration: none;
		color: var(--accent-ink);
		background: var(--accent);
		border-color: var(--accent);
	}
	.menu-dropdown a.menu-account-btn:hover {
		background: var(--accent-strong);
		color: var(--accent-ink);
	}
	@media (max-width: 40rem) {
		.header-inner { flex-wrap: wrap; }
		.header-actions { margin-left: auto; }
	}
	@media (max-width: 32rem) {
		.header-inner { padding: 0.6rem 0.8rem; gap: 0.5rem; }
		.brand { gap: 0.45rem; }
		.brand-text small { display: none; }
		.brand-logo { width: 32px; height: 32px; border-radius: 8px; }
		.menu-btn { min-width: 0; padding-inline: 0.65rem; }
		.menu-dropdown { width: calc(100vw - 1.6rem); }
		.header-actions { gap: 0.35rem; }
	}
</style>
