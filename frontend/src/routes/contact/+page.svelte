<script lang="ts">
	import { base } from '$app/paths';
	import { getContext } from 'svelte';
	import type { AuthUser } from '$lib/auth';

	const CATEGORY_OPTIONS: Record<string, string[]> = {
		'Audio & Playback': [
			'Yamaha C5 Piano Sound',
			'Other Instruments (Guitar, Flute, Sitar)',
			'Pasted Melody Timing or Pitch',
			'WAV / MIDI Export Issue'
		],
		'Account & Sign In': [
			'Sign In or Password Help',
			'Google Sign-In Issue',
			'Profile & Saved Projects',
			'Account Deletion Request'
		],
		'Studio & Tools': [
			'Live Studio Editor',
			'Lyrics Finder',
			'Pitch Tuner',
			'Beat Maker',
			'MIDI Extractor'
		],
		'Feature Request': [
			'New Instrument Suggestion',
			'Notation or Bollywood Preset',
			'UI / Design Improvement'
		],
		'Accessibility': [
			'Screen Reader Support',
			'Keyboard Navigation',
			'Theme / Contrast / Text Size'
		],
		'Privacy & Legal': [
			'Privacy Question',
			'Data Request / Removal',
			'DMCA / Copyright Report'
		],
		'General': [
			'General Question',
			'Feedback or Praise',
			'Other'
		]
	};

	const categories = Object.keys(CATEGORY_OPTIONS);
	const getUser = getContext<(() => AuthUser | null) | undefined>('studio-user');
	const user = $derived(getUser?.() ?? null);

	const accountName = $derived(user?.display_name?.trim() || user?.username?.trim() || '');
	const usernameIsEmail = $derived(Boolean(user?.username && /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(user.username.trim())));
	const accountEmail = $derived(usernameIsEmail ? user!.username.trim() : '');

	let manualEmail = $state('');
	let category = $state(categories[0]);
	let subcategory = $state(CATEGORY_OPTIONS[categories[0]][0]);
	let categoryOpen = $state(false);
	let categoryBtn = $state<HTMLButtonElement | undefined>();
	let categoryWrap = $state<HTMLElement | undefined>();
	let message = $state('');
	let status = $state('');
	let statusIsError = $state(false);
	let submitting = $state(false);

	const subcategories = $derived(CATEGORY_OPTIONS[category] ?? ['Other']);
	const effectiveEmail = $derived(accountEmail || manualEmail.trim());

	function toggleCategory(e?: Event) {
		e?.preventDefault();
		categoryOpen = !categoryOpen;
		categoryBtn?.focus();
	}

	function selectCategory(nextCategory: string) {
		category = nextCategory;
		const options = CATEGORY_OPTIONS[nextCategory] ?? ['Other'];
		subcategory = options[0];
		categoryOpen = false;
		categoryBtn?.focus();
	}

	function onCategoryButtonKeydown(e: KeyboardEvent) {
		if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			toggleCategory();
		} else if (e.key === 'Escape' && categoryOpen) {
			e.preventDefault();
			categoryOpen = false;
			categoryBtn?.focus();
		} else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
			e.preventDefault();
			if (!categoryOpen) {
				categoryOpen = true;
				return;
			}
			const idx = categories.indexOf(category);
			const next =
				e.key === 'ArrowDown'
					? (idx + 1) % categories.length
					: (idx - 1 + categories.length) % categories.length;
			category = categories[next];
			subcategory = (CATEGORY_OPTIONS[category] ?? ['Other'])[0];
		}
	}

	function onOptionKeydown(e: KeyboardEvent, cat: string) {
		if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			selectCategory(cat);
		} else if (e.key === 'Escape') {
			e.preventDefault();
			categoryOpen = false;
			categoryBtn?.focus();
		}
	}

	function onDocClick(e: Event) {
		if (categoryOpen && categoryWrap && !categoryWrap.contains(e.target as Node)) {
			categoryOpen = false;
		}
	}

	$effect(() => {
		document.addEventListener('click', onDocClick);
		return () => document.removeEventListener('click', onDocClick);
	});

	async function sendMessage(e: SubmitEvent) {
		e.preventDefault();
		submitting = true;
		status = '';
		statusIsError = false;
		const subject = `${category} — ${subcategory}`;
		try {
			const res = await fetch(`${base}/api/contact`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				credentials: 'same-origin',
				body: JSON.stringify({
					name: accountName,
					email: effectiveEmail,
					subject,
					message
				})
			});
			const data = (await res.json()) as { ok?: boolean; id?: string; error?: string; message?: string };
			if (!res.ok) {
				statusIsError = true;
				status = data.error ?? 'Could not send message.';
			} else {
				statusIsError = false;
				status = `${data.message ?? 'Message received!'} (Ref: ${data.id})`;
				message = '';
			}
		} catch {
			statusIsError = true;
			status = 'Could not reach the server. Please try again later.';
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Contact Us — Swara Studio</title>
</svelte:head>

<main class="doc-page">
	<h1>Contact Us</h1>
	<p class="intro">
		Have feedback, an audio issue, an accessibility suggestion, or a feature request? Choose a
		category below and send us a message. Your name and email are locked to your signed-in account.
	</p>

	<section class="doc-card">
		<form class="contact-form" onsubmit={sendMessage}>
			<div class="row-two">
				<label class="field">
					<span>Your Name (from your account)</span>
					<input type="text" value={accountName} disabled required />
				</label>
				{#if accountEmail}
					<label class="field">
						<span>Email (from your account)</span>
						<input type="email" value={accountEmail} disabled required />
					</label>
				{:else}
					<label class="field">
						<span>Reply Email</span>
						<input
							type="email"
							required
							bind:value={manualEmail}
							placeholder="you@example.com"
						/>
						<small class="hint">Your account username is not an email address, so enter where we should reply.</small>
					</label>
				{/if}
			</div>

			<div class="row-two">
				<div class="field category-field" bind:this={categoryWrap}>
					<span id="contact-category-label">Category</span>
					<button
						type="button"
						class="category-trigger"
						bind:this={categoryBtn}
						aria-labelledby="contact-category-label"
						aria-haspopup="listbox"
						aria-expanded={categoryOpen}
						aria-controls="contact-category-list"
						onclick={toggleCategory}
						onkeydown={onCategoryButtonKeydown}
					>
						<span>{category}</span>
						<span class="chevron" aria-hidden="true">{categoryOpen ? '▴' : '▾'}</span>
					</button>
					{#if categoryOpen}
						<ul
							id="contact-category-list"
							class="category-list"
							role="listbox"
							aria-labelledby="contact-category-label"
						>
							{#each categories as cat (cat)}
								<li role="presentation">
									<button
										type="button"
										class="category-option"
										class:selected={category === cat}
										role="option"
										aria-selected={category === cat}
										onclick={() => selectCategory(cat)}
										onkeydown={(e) => onOptionKeydown(e, cat)}
									>
										{cat}
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				</div>

				<label class="field">
					<span>Subcategory</span>
					<select bind:value={subcategory} required>
						{#each subcategories as sub}
							<option value={sub}>{sub}</option>
						{/each}
					</select>
				</label>
			</div>

			<label class="field">
				<span>Message</span>
				<textarea
					rows="5"
					required
					minlength="10"
					bind:value={message}
					placeholder="Describe your question, feedback, or issue in detail…"
				></textarea>
			</label>

			<button type="submit" class="btn btn-primary submit-btn" disabled={submitting || !accountName || !effectiveEmail}>
				{submitting ? 'Sending…' : 'Send Message'}
			</button>

			{#if status}
				<p class="status" class:error={statusIsError} role="status">{status}</p>
			{/if}
		</form>
	</section>
</main>

<style>
	.doc-page {
		max-width: 780px;
		width: 100%;
		margin: 0 auto;
		padding: 2rem 1.25rem 3rem;
		display: flex;
		flex-direction: column;
		gap: 1.25rem;
	}
	h1 {
		margin: 0;
		font-size: 2rem;
	}
	.intro {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.6;
	}
	.doc-card {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 16px;
		padding: 1.5rem;
	}
	.contact-form {
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}
	.row-two {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: 0.9rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		font-size: 0.9rem;
	}
	.field input,
	.field select,
	.category-trigger {
		background: var(--bg-input);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 0.55rem 0.7rem;
		min-height: 44px;
		font: inherit;
	}
	.field input:disabled {
		opacity: 0.75;
		cursor: not-allowed;
		pointer-events: none;
	}
	.category-field {
		position: relative;
	}
	.category-trigger {
		display: flex;
		align-items: center;
		justify-content: space-between;
		text-align: left;
		cursor: pointer;
	}
	.category-trigger[aria-expanded='true'] {
		border-color: var(--accent);
	}
	.chevron {
		color: var(--text-muted);
		font-size: 0.85rem;
	}
	.category-list {
		position: absolute;
		top: calc(100% + 0.3rem);
		left: 0;
		right: 0;
		z-index: 30;
		margin: 0;
		padding: 0.35rem;
		list-style: none;
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 10px;
		box-shadow: var(--shadow);
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}
	.category-option {
		width: 100%;
		text-align: left;
		border: 0;
		background: transparent;
		color: var(--text);
		border-radius: 7px;
		padding: 0.5rem 0.65rem;
		min-height: 40px;
		font: inherit;
		cursor: pointer;
	}
	.category-option:hover,
	.category-option:focus-visible {
		background: var(--bg-input);
		color: var(--accent);
	}
	.category-option.selected {
		background: var(--bg-input);
		color: var(--accent);
		font-weight: 650;
	}
	.hint {
		color: var(--text-muted);
		font-size: 0.78rem;
	}
	.submit-btn {
		align-self: flex-start;
		min-width: 10rem;
	}
	.status {
		margin: 0;
		color: var(--secondary);
		font-weight: 600;
	}
	.status.error {
		color: #ff8a80;
	}
</style>
