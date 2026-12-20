<script lang="ts">
	import { base } from '$app/paths';
	import { buildStudioShareLink } from '$lib/sargam';

	const STEPS = 16;
	const TRACKS = [
		{ id: 'kick', name: 'Kick', midi: 36, note: 'C2' },
		{ id: 'snare', name: 'Snare', midi: 38, note: 'D2' },
		{ id: 'clap', name: 'Clap', midi: 39, note: 'D#2' },
		{ id: 'hatc', name: 'Closed Hat', midi: 42, note: 'F#2' },
		{ id: 'hato', name: 'Open Hat', midi: 46, note: 'A#2' },
		{ id: 'tom', name: 'Tom', midi: 45, note: 'A2' }
	];

	function emptyGrid(): boolean[][] {
		return TRACKS.map(() => Array(STEPS).fill(false));
	}

	const PRESETS: Record<string, { bpm: number; grid: number[][] }> = {
		Rock: {
			bpm: 112,
			grid: [
				[0, 6, 8], // Kick
				[4, 12], // Snare
				[], // Clap
				[0, 2, 4, 6, 8, 10, 12, 14], // HatC
				[], // HatO
				[] // Tom
			]
		},
		'Pop 4/4': {
			bpm: 122,
			grid: [
				[0, 4, 8, 12],
				[4, 12],
				[4, 12],
				[2, 6, 10, 14],
				[14],
				[]
			]
		},
		'Lo-Fi': {
			bpm: 84,
			grid: [
				[0, 7, 10],
				[4, 12],
				[],
				[0, 2, 4, 6, 8, 10, 12, 14],
				[15],
				[13]
			]
		},
		'Dholak Feel': {
			bpm: 108,
			grid: [
				[0, 3, 8, 11],
				[4, 6, 12, 14],
				[4, 12],
				[0, 2, 4, 6, 8, 10, 12, 14],
				[],
				[2, 10, 15]
			]
		}
	};

	let grid = $state<boolean[][]>(emptyGrid());
	let bpm = $state(112);
	let playing = $state(false);
	let currentStep = $state(-1);
	let statusText = $state('Click cells to program a groove, or load a preset.');

	let audioCtx: AudioContext | null = null;
	let noiseBuffer: AudioBuffer | null = null;
	let timer: ReturnType<typeof setInterval> | undefined;

	function ensureAudio() {
		if (!audioCtx) {
			audioCtx = new AudioContext();
			const len = Math.floor(audioCtx.sampleRate * 0.4);
			noiseBuffer = audioCtx.createBuffer(1, len, audioCtx.sampleRate);
			const d = noiseBuffer.getChannelData(0);
			for (let i = 0; i < len; i++) d[i] = Math.random() * 2 - 1;
		}
		if (audioCtx.state === 'suspended') void audioCtx.resume();
	}

	function triggerDrum(id: string) {
		ensureAudio();
		if (!audioCtx || !noiseBuffer) return;
		const t = audioCtx.currentTime;
		if (id === 'kick') {
			const osc = audioCtx.createOscillator();
			const g = audioCtx.createGain();
			osc.type = 'sine';
			osc.frequency.setValueAtTime(145, t);
			osc.frequency.exponentialRampToValueAtTime(42, t + 0.14);
			g.gain.setValueAtTime(0.9, t);
			g.gain.exponentialRampToValueAtTime(0.001, t + 0.3);
			osc.connect(g); g.connect(audioCtx.destination);
			osc.start(t); osc.stop(t + 0.32);
		} else if (id === 'snare' || id === 'clap') {
			const src = audioCtx.createBufferSource();
			src.buffer = noiseBuffer;
			const bp = audioCtx.createBiquadFilter();
			bp.type = 'bandpass';
			bp.frequency.value = id === 'clap' ? 1650 : 1200;
			const g = audioCtx.createGain();
			g.gain.setValueAtTime(0.6, t);
			g.gain.exponentialRampToValueAtTime(0.001, t + (id === 'clap' ? 0.16 : 0.2));
			src.connect(bp); bp.connect(g); g.connect(audioCtx.destination);
			src.start(t); src.stop(t + 0.22);
		} else if (id === 'hatc' || id === 'hato') {
			const src = audioCtx.createBufferSource();
			src.buffer = noiseBuffer;
			const hp = audioCtx.createBiquadFilter();
			hp.type = 'highpass';
			hp.frequency.value = 7200;
			const dur = id === 'hato' ? 0.26 : 0.065;
			const g = audioCtx.createGain();
			g.gain.setValueAtTime(0.32, t);
			g.gain.exponentialRampToValueAtTime(0.001, t + dur);
			src.connect(hp); hp.connect(g); g.connect(audioCtx.destination);
			src.start(t); src.stop(t + dur + 0.02);
		} else {
			const osc = audioCtx.createOscillator();
			const g = audioCtx.createGain();
			osc.type = 'sine';
			osc.frequency.setValueAtTime(170, t);
			osc.frequency.exponentialRampToValueAtTime(85, t + 0.18);
			g.gain.setValueAtTime(0.65, t);
			g.gain.exponentialRampToValueAtTime(0.001, t + 0.24);
			osc.connect(g); g.connect(audioCtx.destination);
			osc.start(t); osc.stop(t + 0.26);
		}
	}

	function toggleCell(row: number, col: number) {
		grid[row][col] = !grid[row][col];
		if (grid[row][col]) triggerDrum(TRACKS[row].id);
	}

	function loadPreset(name: string) {
		const p = PRESETS[name];
		if (!p) return;
		bpm = p.bpm;
		const next = emptyGrid();
		p.grid.forEach((cols, r) => cols.forEach((c) => { next[r][c] = true; }));
		grid = next;
		statusText = `Loaded "${name}" preset (${p.bpm} BPM).`;
	}

	function togglePlay() {
		if (playing) {
			playing = false;
			clearInterval(timer);
			currentStep = -1;
			return;
		}
		ensureAudio();
		playing = true;
		let step = 0;
		const tick = () => {
			currentStep = step;
			TRACKS.forEach((tr, r) => {
				if (grid[r][step]) triggerDrum(tr.id);
			});
			step = (step + 1) % STEPS;
		};
		tick();
		const stepMs = (60 / bpm / 4) * 1000;
		timer = setInterval(tick, stepMs);
	}

	function clearGrid() {
		grid = emptyGrid();
		statusText = 'Pattern cleared.';
	}

	function buildPatternText(): string {
		const tokens: string[] = [];
		for (let c = 0; c < STEPS; c++) {
			const hits = TRACKS.filter((_, r) => grid[r][c]).map((t) => t.note);
			if (hits.length === 0) tokens.push('-:0.25');
			else if (hits.length === 1) tokens.push(`${hits[0]}:0.25`);
			else tokens.push(`[${hits.join(' ')}]:0.25`);
		}
		return tokens.join(' ');
	}

	async function copyAsStudioNotes() {
		const text = `// Drum Pattern (${bpm} BPM)\n${buildPatternText()}`;
		try {
			await navigator.clipboard.writeText(text);
			statusText = `Copied pattern (${bpm} BPM). Use "Open in Studio" to load notes and tempo automatically.`;
		} catch {
			statusText = text;
		}
	}

	const studioBeatLink = $derived(
		buildStudioShareLink({ notes: buildPatternText(), bpm, instrument: 'drum-kit' })
	);

	$effect(() => {
		if (!playing) return;
		clearInterval(timer);
		const stepMs = (60 / bpm / 4) * 1000;
		timer = setInterval(() => {
			const next = (currentStep + 1) % STEPS;
			currentStep = next;
			TRACKS.forEach((tr, r) => {
				if (grid[r][next]) triggerDrum(tr.id);
			});
		}, stepMs);
		return () => clearInterval(timer);
	});

	$effect(() => {
		return () => {
			clearInterval(timer);
			void audioCtx?.close();
			audioCtx = null;
		};
	});

	loadPreset('Rock');
</script>

<svelte:head>
	<title>Beat &amp; Drum Pattern Maker — Swara Studio Tools</title>
</svelte:head>

<main class="beat-wrap">
	<header class="head">
		<a class="back-link" href={`${base}/tools/`}>← Back to Tools</a>
		<h1>Beat &amp; Drum Pattern Maker</h1>
		<p class="lead">Program 16-step drum loops right in your browser and copy them straight into Live Studio.</p>
	</header>

	<section class="toolbar">
		<div class="btn-group">
			<button type="button" class="btn btn-primary" onclick={togglePlay}>{playing ? 'Stop' : 'Play Loop'}</button>
			<button type="button" class="btn" onclick={clearGrid}>Clear</button>
			<button type="button" class="btn btn-secondary" onclick={() => void copyAsStudioNotes()}>Copy for Studio</button>
			<a class="btn btn-secondary" href={studioBeatLink}>Open in Studio</a>
		</div>
		<label class="bpm-ctrl">
			<span>BPM: <strong>{bpm}</strong></span>
			<input type="range" min="60" max="180" bind:value={bpm} />
		</label>
	</section>

	<div class="preset-row" role="group" aria-label="Drum presets">
		<span class="muted">Presets:</span>
		{#each Object.keys(PRESETS) as name (name)}
			<button type="button" class="chip" onclick={() => loadPreset(name)}>{name}</button>
		{/each}
	</div>

	<p class="status" role="status">{statusText}</p>

	<section class="grid-scroll" aria-label="16-step drum sequencer">
		<div class="seq-grid">
			{#each TRACKS as track, r (track.id)}
				<div class="seq-row">
					<button type="button" class="track-label" onclick={() => triggerDrum(track.id)}>
						{track.name}
					</button>
					<div class="steps">
						{#each grid[r] as active, c (c)}
							<button
								type="button"
								class="cell"
								class:on={active}
								class:now={currentStep === c}
								class:beat={c % 4 === 0}
								aria-label={`${track.name} step ${c + 1} ${active ? 'on' : 'off'}`}
								aria-pressed={active}
								onclick={() => toggleCell(r, c)}
							></button>
						{/each}
					</div>
				</div>
			{/each}
		</div>
	</section>
</main>

<style>
	.beat-wrap { max-width: 1120px; margin: 0 auto; padding: 2rem 1.25rem 3.5rem; display: flex; flex-direction: column; gap: 1.2rem; }
	.back-link { color: var(--accent); text-decoration: none; font-weight: 600; font-size: 0.9rem; }
	h1 { margin: 0.25rem 0 0.35rem; }
	.lead, .muted, .status { margin: 0; color: var(--text-muted); }
	.toolbar { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 1rem; background: var(--bg-panel); border: 1px solid var(--border); border-radius: 14px; padding: 0.9rem 1.1rem; }
	.btn-group { display: flex; flex-wrap: wrap; gap: 0.5rem; }
	.bpm-ctrl { display: flex; align-items: center; gap: 0.75rem; min-width: 220px; }
	.preset-row { display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; }
	.chip { padding: 0.3rem 0.75rem; border-radius: 999px; border: 1px solid var(--border); background: var(--bg-input); color: var(--text); cursor: pointer; font-size: 0.85rem; }
	.chip:hover { border-color: var(--accent); }
	.grid-scroll { overflow-x: auto; background: var(--bg-panel); border: 1px solid var(--border); border-radius: 16px; padding: 1.1rem; }
	.seq-grid { display: flex; flex-direction: column; gap: 0.55rem; min-width: 680px; }
	.seq-row { display: flex; align-items: center; gap: 0.65rem; }
	.track-label { width: 108px; flex-shrink: 0; text-align: left; padding: 0.55rem 0.7rem; border-radius: 8px; border: 1px solid var(--border); background: var(--bg-input); color: var(--text); font-weight: 600; cursor: pointer; }
	.steps { display: grid; grid-template-columns: repeat(16, 1fr); gap: 0.35rem; flex: 1; }
	.cell { height: 38px; border-radius: 6px; border: 1px solid var(--border); background: var(--bg-input); cursor: pointer; }
	.cell.beat { border-color: rgba(255, 255, 255, 0.25); }
	.cell.on { background: var(--accent); border-color: var(--accent); }
	.cell.now { outline: 2px solid #fff; outline-offset: 1px; }
</style>
