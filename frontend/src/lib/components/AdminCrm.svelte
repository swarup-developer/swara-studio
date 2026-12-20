<script lang="ts">
	import { onMount } from 'svelte';
	import { base } from '$app/paths';

	interface Props {
		token: string;
		role: string;
	}
	let { token, role }: Props = $props();

	interface Lead {
		target_type: string;
		target_id: string;
		name: string;
		email: string;
		subject: string;
		status: string;
		created_at: number;
		note_count: number;
		reply_count: number;
	}

	interface Note {
		id: string;
		author: string;
		note: string;
		created_at: number;
	}

	let leads = $state<Lead[]>([]);
	let filter = $state<'all' | 'contact' | 'report' | 'user'>('all');
	let search = $state('');
	let selected = $state<Lead | null>(null);
	let notes = $state<Note[]>([]);
	let newNote = $state('');
	let replySubject = $state('');
	let replyBody = $state('');
	let statusText = $state('');
	let errorText = $state('');
	let busy = $state(false);
	let notesReqId = 0;

	const filtered = $derived(
		leads.filter((l) => {
			if (filter !== 'all' && l.target_type !== filter) return false;
			if (!search.trim()) return true;
			const q = search.trim().toLowerCase();
			return (
				l.name.toLowerCase().includes(q) ||
				l.email.toLowerCase().includes(q) ||
				l.subject.toLowerCase().includes(q) ||
				l.status.toLowerCase().includes(q)
			);
		})
	);

	async function loadLeads() {
		errorText = '';
		try {
			const res = await fetch(`${base}/api/admin/crm/leads`, {
				headers: { Authorization: `Bearer ${token}` }
			});
			if (!res.ok) throw new Error('Could not load CRM directory.');
			leads = (await res.json()) as Lead[];
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'CRM load failed.';
		}
	}

	async function selectLead(l: Lead) {
		const reqId = ++notesReqId;
		selected = l;
		notes = [];
		replySubject = l.subject.startsWith('Re:') ? l.subject : `Re: ${l.subject}`;
		replyBody = '';
		newNote = '';
		statusText = '';
		errorText = '';
		try {
			const res = await fetch(
				`${base}/api/admin/crm/notes/${encodeURIComponent(l.target_type)}/${encodeURIComponent(l.target_id)}`,
				{ headers: { Authorization: `Bearer ${token}` } }
			);
			if (reqId !== notesReqId) return;
			const loaded = res.ok ? ((await res.json()) as Note[]) : [];
			if (reqId === notesReqId) notes = loaded;
		} catch {
			if (reqId === notesReqId) notes = [];
		}
	}

	async function addNote() {
		if (!selected || !newNote.trim()) return;
		const selection = notesReqId;
		busy = true;
		errorText = '';
		try {
			const res = await fetch(`${base}/api/admin/crm/notes`, {
				method: 'POST',
				headers: {
					'Content-Type': 'application/json',
					Authorization: `Bearer ${token}`
				},
				body: JSON.stringify({
					target_type: selected.target_type,
					target_id: selected.target_id,
					note: newNote.trim()
				})
			});
			const d = await res.json();
			if (selection !== notesReqId) return;
			if (!res.ok) {
				errorText = d.error ?? 'Failed to save note.';
				return;
			}
			notes = [d as Note, ...notes];
			newNote = '';
			statusText = 'CRM note saved.';
			await loadLeads();
		} catch {
			if (selection === notesReqId) errorText = 'Network error while saving CRM note.';
		} finally {
			busy = false;
		}
	}

	async function sendReply() {
		if (!selected || !replySubject.trim() || !replyBody.trim()) return;
		const selection = notesReqId;
		busy = true;
		errorText = '';
		statusText = '';
		try {
			const res = await fetch(`${base}/api/admin/crm/reply`, {
				method: 'POST',
				headers: {
					'Content-Type': 'application/json',
					Authorization: `Bearer ${token}`
				},
				body: JSON.stringify({
					target_type: selected.target_type,
					target_id: selected.target_id,
					recipient_email: selected.email,
					subject: replySubject.trim(),
					body: replyBody.trim()
				})
			});
			const d = await res.json();
			if (selection !== notesReqId) return;
			if (!res.ok) {
				errorText = d.error ?? 'Could not send email reply.';
				return;
			}
			if (d.delivery_status === 'sent') {
				statusText = `Email sent to ${selected.email}.`;
				replyBody = '';
			} else {
				errorText = `Reply logged, but SMTP delivery failed: ${d.error_detail ?? 'check server mail config'}`;
			}
			await loadLeads();
		} catch {
			if (selection === notesReqId) errorText = 'Network error while sending reply.';
		} finally {
			busy = false;
		}
	}

	async function exportCsv() {
		errorText = '';
		try {
			const res = await fetch(`${base}/api/admin/crm/export.csv`, {
				headers: { Authorization: `Bearer ${token}` }
			});
			if (!res.ok) throw new Error('CSV export failed.');
			const blob = await res.blob();
			const url = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = url;
			a.download = 'swara-crm-leads.csv';
			a.click();
			URL.revokeObjectURL(url);
			statusText = 'Exported swara-crm-leads.csv';
		} catch (e) {
			errorText = e instanceof Error ? e.message : 'Export failed.';
		}
	}

	onMount(() => {
		void loadLeads();
	});
</script>

<section class="crm-wrap">
	<div class="crm-head">
		<div>
			<h2>CRM &amp; Direct Email Replies</h2>
			<p class="muted">Track members, contact messages, and reports. Add notes, send replies via server mail, and export CSV.</p>
		</div>
		<div class="crm-top-actions">
			<button type="button" class="btn" onclick={() => void loadLeads()}>Refresh</button>
			{#if role === 'owner'}
				<button type="button" class="btn btn-primary" onclick={() => void exportCsv()}>Export CSV</button>
			{/if}
		</div>
	</div>

	{#if statusText}<p class="crm-msg ok" role="status">{statusText}</p>{/if}
	{#if errorText}<p class="crm-msg err" role="alert">{errorText}</p>{/if}

	<div class="crm-toolbar">
		<input type="search" placeholder="Search name, email, subject, status..." bind:value={search} />
		<div class="chips" role="group" aria-label="Filter leads">
			<button type="button" class:active={filter === 'all'} onclick={() => (filter = 'all')}>All ({leads.length})</button>
			<button type="button" class:active={filter === 'contact'} onclick={() => (filter = 'contact')}>Contacts</button>
			<button type="button" class:active={filter === 'report'} onclick={() => (filter = 'report')}>Reports</button>
			<button type="button" class:active={filter === 'user'} onclick={() => (filter = 'user')}>Users</button>
		</div>
	</div>

	<div class="crm-grid">
		<div class="lead-list">
			{#each filtered as l (`${l.target_type}:${l.target_id}`)}
				<button
					type="button"
					class="lead-row"
					class:selected={selected?.target_type === l.target_type && selected?.target_id === l.target_id}
					onclick={() => void selectLead(l)}
				>
					<div class="lead-top">
						<span class="tag">{l.target_type}</span>
						<span class="status">{l.status}</span>
					</div>
					<strong>{l.name}</strong>
					<small>{l.email}</small>
					<small class="subj">{l.subject}</small>
					<small class="counts">{l.note_count} notes • {l.reply_count} replies</small>
				</button>
			{:else}
				<p class="muted">No matching CRM records.</p>
			{/each}
		</div>

		<div class="lead-detail">
			{#if !selected}
				<p class="muted">Select a contact, report, or user on the left to view notes or send an email reply.</p>
			{:else}
				<h3>{selected.name}</h3>
				<p class="muted"><code>{selected.email}</code> • {selected.subject} • Status: <strong>{selected.status}</strong></p>

				{#if role === 'owner' && selected.email.includes('@')}
					<div class="box">
						<h4>Send Direct Email Reply</h4>
						<input type="text" bind:value={replySubject} placeholder="Email subject" />
						<textarea rows="4" bind:value={replyBody} placeholder="Write your reply to send directly to the user's email..."></textarea>
						<button type="button" class="btn btn-primary" disabled={busy || !replyBody.trim()} onclick={() => void sendReply()}>
							{busy ? 'Sending...' : 'Send Email Reply'}
						</button>
					</div>
				{/if}

				<div class="box">
					<h4>Internal CRM Notes</h4>
					<div class="note-add">
						<textarea rows="2" bind:value={newNote} placeholder="Add follow-up note..."></textarea>
						<button type="button" class="btn" disabled={busy || !newNote.trim()} onclick={() => void addNote()}>Add Note</button>
					</div>
					{#each notes as n (n.id)}
						<div class="note-item">
							<small><strong>{n.author}</strong> • {new Date(n.created_at * 1000).toLocaleString()}</small>
							<p>{n.note}</p>
						</div>
					{:else}
						<p class="muted">No notes yet.</p>
					{/each}
				</div>
			{/if}
		</div>
	</div>
</section>

<style>
	.crm-wrap { display: flex; flex-direction: column; gap: 1rem; }
	.crm-head { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-start; gap: 1rem; }
	.crm-head h2 { margin: 0 0 0.25rem; }
	.crm-top-actions { display: flex; gap: 0.5rem; }
	.crm-msg { margin: 0; padding: 0.65rem 0.9rem; border-radius: 8px; background: var(--bg-panel); }
	.crm-msg.ok { border: 1px solid var(--accent); }
	.crm-msg.err { border: 1px solid #ef4444; color: #fca5a5; }
	.crm-toolbar { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; }
	.crm-toolbar input { flex: 1; min-width: 220px; }
	.chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
	.chips button { padding: 0.4rem 0.75rem; border-radius: 999px; border: 1px solid var(--border); background: var(--bg-input); color: var(--text); cursor: pointer; }
	.chips button.active { background: var(--accent); color: #000; border-color: var(--accent); font-weight: 700; }
	.crm-grid { display: grid; grid-template-columns: minmax(260px, 1fr) minmax(300px, 1.4fr); gap: 1rem; }
	@media (max-width: 820px) { .crm-grid { grid-template-columns: 1fr; } }
	.lead-list { display: flex; flex-direction: column; gap: 0.5rem; max-height: 600px; overflow-y: auto; }
	.lead-row { text-align: left; display: flex; flex-direction: column; gap: 0.2rem; padding: 0.8rem; border-radius: 10px; border: 1px solid var(--border); background: var(--bg-panel); color: var(--text); cursor: pointer; }
	.lead-row.selected { border-color: var(--accent); }
	.lead-top { display: flex; justify-content: space-between; font-size: 0.72rem; text-transform: uppercase; color: var(--accent); font-weight: 700; }
	.lead-row small { color: var(--text-muted); }
	.lead-detail { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 12px; padding: 1.1rem; display: flex; flex-direction: column; gap: 0.9rem; }
	.lead-detail h3, .lead-detail h4 { margin: 0; }
	.box { display: flex; flex-direction: column; gap: 0.55rem; padding-top: 0.65rem; border-top: 1px solid var(--border); }
	.note-add { display: flex; flex-direction: column; gap: 0.4rem; }
	.note-item { padding: 0.6rem; border-radius: 8px; background: var(--bg-input); border: 1px solid var(--border); }
	.note-item p { margin: 0.25rem 0 0; }
	.muted { color: var(--text-muted); margin: 0; }
</style>
