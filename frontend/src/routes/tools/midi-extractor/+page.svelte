<script lang="ts">
	import { base } from '$app/paths';
	import { parseMidiBuffer } from '$lib/midi';
	import { midiToWestern } from '$lib/parser';

	const WESTERN_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
	const SARGAM_NAMES = ['Sa', 're', 'Re', 'ga', 'Ga', 'Ma', 'Ma#', 'Pa', 'dha', 'Dha', 'ni', 'Ni'];
	let fileReqId = 0;

	let fileName = $state('');
	let bpm = $state(120);
	let sargamRoot = $state(60); // C4
	let westernText = $state('');
	let noteCount = $state(0);
	let errorText = $state('');
	let statusText = $state('Upload any .mid / .midi file to extract clean Western & Indian Sargam notes.');

	function convertTokenToSargam(token: string, root: number): string {
		return token.replace(/([A-G])([#b]?)(-?\d+)/g, (_m, letter: string, acc: string, octS: string) => {
			const basePc: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
			let pc = basePc[letter] ?? 0;
			if (acc === '#') pc += 1;
			if (acc === 'b') pc -= 1;
			const midi = (parseInt(octS, 10) + 1) * 12 + pc;
			const rel = midi - root;
			const name = SARGAM_NAMES[((rel % 12) + 12) % 12];
			const octDiff = Math.floor(rel / 12);
			if (octDiff < 0) return '.'.repeat(Math.abs(octDiff)) + name;
			if (octDiff > 0) return name + "'".repeat(octDiff);
			return name;
		});
	}

	const sargamText = $derived(westernText ? convertTokenToSargam(westernText, sargamRoot) : '');

	async function handleFile(e: Event) {
		const input = e.target as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		const reqId = ++fileReqId;
		errorText = '';
		statusText = '';
		try {
			const buffer = await file.arrayBuffer();
			if (reqId !== fileReqId) return;
			const parsed = parseMidiBuffer(buffer);
			fileName = file.name;
			bpm = Math.round(parsed.bpm);
			const tokens: string[] = [];
			let cursor = 0;
			for (const ev of parsed.events) {
				const gap = Number((ev.startBeat - cursor).toFixed(3));
				if (gap > 0.01) tokens.push(`-:${gap}`);
				const names = ev.midi.map(midiToWestern);
				const dur = Number(Math.max(0.0625, ev.durationBeats).toFixed(3));
				const baseTok = names.length === 1 ? names[0] : `[${names.join(' ')}]`;
				tokens.push(dur === 1 ? baseTok : `${baseTok}:${dur}`);
				cursor = ev.startBeat + ev.durationBeats;
			}
			westernText = tokens.join(' ');
			noteCount = parsed.events.length;
			statusText = `Extracted ${noteCount} note events from "${file.name}" (${bpm} BPM).`;
		} catch (err) {
			errorText = err instanceof Error ? err.message : 'Could not parse MIDI file.';
			westernText = '';
			noteCount = 0;
		}
	}

	async function copyText(text: string, label: string) {
		try {
			await navigator.clipboard.writeText(text);
			statusText = `Copied ${label} notes to clipboard.`;
		} catch {
			errorText = 'Could not copy automatically.';
		}
	}

	function downloadTxt(text: string, suffix: string) {
		const name = (fileName.replace(/\.midi?$/i, '') || 'extracted-notes') + `-${suffix}.txt`;
		const blob = new Blob([text], { type: 'text/plain;charset=utf-8' });
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = name;
		a.click();
		URL.revokeObjectURL(url);
	}

	const studioLink = $derived.by(() => {
		if (!westernText || typeof btoa === 'undefined') return `${base}/studio/`;
		try {
			const payload = btoa(
				unescape(encodeURIComponent(JSON.stringify({ n: westernText, b: bpm, i: 'splendid-grand', t: 0, r: sargamRoot })))
			);
			return `${base}/studio/#score=${payload}`;
		} catch {
			return `${base}/studio/`;
		}
	});
</script>

<svelte:head>
	<title>MIDI-to-Notes Extractor — Swara Studio Tools</title>
</svelte:head>

<main class="midi-wrap">
	<header class="head">
		<a class="back-link" href={`${base}/tools/`}>← Back to Tools</a>
		<h1>MIDI-to-Notes Extractor</h1>
		<p class="lead">Drop any <code>.mid</code> file to extract clean Western and Indian Sargam notation — 100% locally in your browser.</p>
	</header>

	<section class="upload-card">
		<label class="file-label">
			<span>Select MIDI File (.mid / .midi)</span>
			<input type="file" accept=".mid,.midi,audio/midi" onchange={(e) => void handleFile(e)} />
		</label>
		<label class="field">
			<span>Sargam Tonic (Sa)</span>
			<select bind:value={sargamRoot}>
				{#each WESTERN_NAMES as name, i (name)}
					<option value={60 + i}>{name}4</option>
				{/each}
			</select>
		</label>
	</section>

	{#if statusText}<p class="msg ok" role="status">{statusText}</p>{/if}
	{#if errorText}<p class="msg err" role="alert">{errorText}</p>{/if}

	{#if westernText}
		<div class="out-grid">
			<section class="panel">
				<div class="panel-head">
					<h2>Western Notes ({noteCount} notes • {bpm} BPM)</h2>
					<div class="btn-row">
						<button type="button" class="btn" onclick={() => void copyText(westernText, 'Western')}>Copy</button>
						<button type="button" class="btn" onclick={() => downloadTxt(westernText, 'western')}>.txt</button>
						<a class="btn btn-primary" href={studioLink}>Open in Studio</a>
					</div>
				</div>
				<pre class="notes-box">{westernText}</pre>
			</section>

			<section class="panel">
				<div class="panel-head">
					<h2>Indian Sargam Notes</h2>
					<div class="btn-row">
						<button type="button" class="btn" onclick={() => void copyText(sargamText, 'Sargam')}>Copy</button>
						<button type="button" class="btn" onclick={() => downloadTxt(sargamText, 'sargam')}>.txt</button>
					</div>
				</div>
				<pre class="notes-box">{sargamText}</pre>
			</section>
		</div>
	{/if}
</main>

<style>
	.midi-wrap { max-width: 1120px; margin: 0 auto; padding: 2rem 1.25rem 3.5rem; display: flex; flex-direction: column; gap: 1.25rem; }
	.back-link { color: var(--accent); text-decoration: none; font-weight: 600; font-size: 0.9rem; }
	h1 { margin: 0.25rem 0 0.35rem; }
	.lead { margin: 0; color: var(--text-muted); }
	.upload-card { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 16px; padding: 1.25rem; display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 1rem; }
	.file-label, .field { display: flex; flex-direction: column; gap: 0.35rem; font-weight: 600; }
	.msg { margin: 0; padding: 0.7rem 0.95rem; border-radius: 10px; background: var(--bg-panel); }
	.msg.ok { border: 1px solid var(--accent); }
	.msg.err { border: 1px solid #ef4444; color: #fca5a5; }
	.out-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 1.2rem; }
	.panel { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 16px; padding: 1.25rem; display: flex; flex-direction: column; gap: 0.85rem; }
	.panel-head { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 0.6rem; }
	.panel-head h2 { margin: 0; font-size: 1.1rem; }
	.btn-row { display: flex; flex-wrap: wrap; gap: 0.4rem; }
	.notes-box { margin: 0; white-space: pre-wrap; word-break: break-word; background: var(--bg-input); border: 1px solid var(--border); border-radius: 10px; padding: 0.9rem; max-height: 420px; overflow-y: auto; line-height: 1.65; }
</style>
