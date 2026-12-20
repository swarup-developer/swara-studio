<script lang="ts">
	let name = $state('');
	let email = $state('');
	let subject = $state('');
	let message = $state('');
	let status = $state('');
	let submitting = $state(false);

	async function sendMessage(e: SubmitEvent) {
		e.preventDefault();
		submitting = true;
		status = '';
		try {
			const res = await fetch('../api/contact', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ name, email, subject, message })
			});
			const data = (await res.json()) as { ok?: boolean; id?: string; error?: string; message?: string };
			if (!res.ok) {
				status = data.error ?? 'Could not send message.';
			} else {
				status = `${data.message ?? 'Message received!'} (Ref: ${data.id})`;
				subject = '';
				message = '';
			}
		} catch {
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
		Have feedback, an instrument request, an accessibility suggestion, or a general question? Send
		us a message and our team will be notified right away.
	</p>

	<section class="doc-card">
		<form class="contact-form" onsubmit={sendMessage}>
			<label class="field">
				<span>Your Name</span>
				<input type="text" required bind:value={name} placeholder="Full name" />
			</label>
			<label class="field">
				<span>Email</span>
				<input type="email" required bind:value={email} placeholder="you@example.com" />
			</label>
			<label class="field">
				<span>Subject</span>
				<input type="text" required bind:value={subject} placeholder="e.g. Feature idea or support" />
			</label>
			<label class="field">
				<span>Message</span>
				<textarea rows="5" required minlength="10" bind:value={message} placeholder="Write your message here…"></textarea>
			</label>
			<button type="submit" class="btn btn-primary" disabled={submitting}>
				{submitting ? 'Sending…' : 'Send Message'}
			</button>
			{#if status}
				<p class="status" role="status">{status}</p>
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
		gap: 0.85rem;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		font-size: 0.9rem;
	}
	.field input {
		background: var(--bg-input);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 0.55rem 0.7rem;
		min-height: 44px;
		font: inherit;
	}
	.status {
		margin: 0;
		color: var(--secondary);
		font-weight: 600;
	}
</style>
