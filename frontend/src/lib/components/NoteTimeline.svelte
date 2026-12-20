<script lang="ts">
	import { midiToWestern, type NoteEvent } from '$lib/parser';

	let {
		events = [],
		currentIndex = -1,
		audibleScrub = true,
		transpose = 0,
		onAudition
	}: {
		events?: NoteEvent[];
		currentIndex?: number;
		audibleScrub?: boolean;
		transpose?: number;
		onAudition: (index: number) => void;
	} = $props();
</script>

<details class="timeline-details" open>
	<summary>Accessible Note Timeline (Screen-Reader Friendly)</summary>
	<div class="timeline-scroll">
		<table class="timeline-table" aria-label="Parsed musical note events">
			<thead>
				<tr>
					<th scope="col">#</th>
					<th scope="col">Note / Chord</th>
					<th scope="col">Pitch</th>
					<th scope="col">Beat</th>
					<th scope="col">Length</th>
					<th scope="col">Action</th>
				</tr>
			</thead>
			<tbody>
				{#if events.length === 0}
					<tr>
						<td colspan="6" class="empty-cell">No notes yet. Type or load a demo melody.</td>
					</tr>
				{:else}
					{#each events as ev, idx (idx)}
						<tr aria-current={idx === currentIndex ? "true" : undefined} class:is-current={idx === currentIndex}>
							<td>{idx + 1}</td>
							<td><code>{ev.label}</code></td>
							<td>
								{ev.midi.map((m) => midiToWestern(Math.max(21, Math.min(108, m + transpose)))).join(' ')}
							</td>
							<td>{ev.startBeat.toFixed(1)}</td>
							<td>{ev.durationBeats.toFixed(2)}</td>
							<td>
								<button
									type="button"
									class="btn btn-tiny"
									aria-label={`${audibleScrub ? 'Hear' : 'Select'} event ${idx + 1}: ${ev.label}`}
									onclick={() => onAudition(idx)}
								>
									{audibleScrub ? 'Hear' : 'Select'}
								</button>
							</td>
						</tr>
					{/each}
				{/if}
			</tbody>
		</table>
	</div>
</details>

<style>
	.timeline-details {
		border-top: 1px solid var(--border);
		padding-top: 0.65rem;
	}
	.timeline-details summary {
		cursor: pointer;
		font-weight: 700;
		min-height: 44px;
		display: flex;
		align-items: center;
	}
	.timeline-scroll {
		max-height: 220px;
		overflow: auto;
		border: 1px solid var(--border);
		border-radius: 8px;
	}
	.timeline-table {
		width: 100%;
		border-collapse: collapse;
		font-size: 0.82rem;
	}
	.timeline-table th,
	.timeline-table td {
		text-align: left;
		padding: 0.45rem 0.6rem;
		border-bottom: 1px solid var(--border);
	}
	.timeline-table th {
		background: var(--bg-input);
		position: sticky;
		top: 0;
	}
	.timeline-table tr.is-current {
		background: rgba(242, 183, 73, 0.22);
		font-weight: 700;
	}
	:global(html[data-theme='high-contrast']) .timeline-table tr.is-current {
		background: #ffd400;
		color: #000000;
	}
	.empty-cell {
		color: var(--text-muted);
		text-align: center;
	}
</style>
