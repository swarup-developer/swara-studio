<script lang="ts">
	import { base } from '$app/paths';

	const WESTERN_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
	const SARGAM_NAMES = ['Sa', 'Re(k)', 'Re', 'Ga(k)', 'Ga', 'Ma', 'Ma(t)', 'Pa', 'Dha(k)', 'Dha', 'Ni(k)', 'Ni'];

	let listening = $state(false);
	let starting = $state(false);
	let destroyed = false;
	let lastSpokenNote = '';
	let lastSpokenAt = -Infinity;
	let spokenStatus = $state('');
	let errorText = $state('');
	let a4Ref = $state(440);
	let sargamRoot = $state(0); // 0=C, 1=C#, ...
	let freq = $state(0);
	let noteName = $state('—');
	let octave = $state('');
	let swara = $state('—');
	let cents = $state(0);

	let audioCtx: AudioContext | null = null;
	let analyser: AnalyserNode | null = null;
	let stream: MediaStream | null = null;
	let rafId = 0;

	function autoCorrelate(buf: Float32Array, sampleRate: number): number {
		let rms = 0;
		for (let i = 0; i < buf.length; i++) rms += buf[i] * buf[i];
		rms = Math.sqrt(rms / buf.length);
		if (rms < 0.015) return -1;

		let r1 = 0;
		let r2 = buf.length - 1;
		const thres = 0.2;
		for (let i = 0; i < buf.length / 2; i++) {
			if (Math.abs(buf[i]) < thres) { r1 = i; break; }
		}
		for (let i = 1; i < buf.length / 2; i++) {
			if (Math.abs(buf[buf.length - i]) < thres) { r2 = buf.length - i; break; }
		}
		const trimmed = buf.slice(r1, r2);
		const size = trimmed.length;
		if (size < 64) return -1;

		const c = new Float32Array(size);
		for (let i = 0; i < size; i++) {
			let sum = 0;
			for (let j = 0; j < size - i; j++) sum += trimmed[j] * trimmed[j + i];
			c[i] = sum;
		}
		let d = 0;
		while (d < size - 1 && c[d] > c[d + 1]) d++;
		let maxVal = -1;
		let maxPos = -1;
		for (let i = d; i < size; i++) {
			if (c[i] > maxVal) { maxVal = c[i]; maxPos = i; }
		}
		if (maxPos <= 0 || maxPos >= size - 1) return -1;
		// Parabolic interpolation for higher accuracy on treble notes
		const x1 = c[maxPos - 1];
		const x2 = c[maxPos];
		const x3 = c[maxPos + 1];
		const a = (x1 + x3 - 2 * x2) / 2;
		const b = (x3 - x1) / 2;
		const refinedPos = a ? maxPos - b / (2 * a) : maxPos;
		return sampleRate / refinedPos;
	}

	function updatePitch() {
		if (!analyser || !audioCtx || !listening) return;
		const buf = new Float32Array(analyser.fftSize);
		analyser.getFloatTimeDomainData(buf);
		const hz = autoCorrelate(buf, audioCtx.sampleRate);
		if (hz > 55 && hz < 2000) {
			freq = hz;
			const midiFloat = 12 * (Math.log(hz / a4Ref) / Math.log(2)) + 69;
			const midi = Math.round(midiFloat);
			const pc = ((midi % 12) + 12) % 12;
			noteName = WESTERN_NAMES[pc];
			octave = String(Math.floor(midi / 12) - 1);
			swara = SARGAM_NAMES[(pc - sargamRoot + 12) % 12];
			cents = Math.max(-50, Math.min(50, Math.round((midiFloat - midi) * 100)));
			const key = `${noteName}${octave}:${Math.abs(cents) <= 5 ? 'in' : 'out'}`;
			if (key !== lastSpokenNote && performance.now() - lastSpokenAt >= 750) {
				lastSpokenAt = performance.now();
				lastSpokenNote = key;
				spokenStatus = `${noteName}${octave} (${swara}), ${Math.abs(cents) <= 5 ? 'in tune' : `${cents > 0 ? 'sharp' : 'flat'} ${Math.abs(cents)} cents`}`;
			}
		} else {
			freq = 0;
			noteName = '—';
			octave = '';
			swara = '—';
			cents = 0;
			lastSpokenNote = '';
			spokenStatus = '';
		}
		rafId = requestAnimationFrame(updatePitch);
	}

	async function startTuner() {
		if (listening || starting) return;
		errorText = '';
		if (typeof navigator === 'undefined' || !navigator.mediaDevices?.getUserMedia) {
			errorText = 'Microphone access is not supported in this browser.';
			return;
		}
		starting = true;
		try {
			const s = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false } });
			if (destroyed) {
				s.getTracks().forEach((t) => t.stop());
				return;
			}
			stream = s;
			s.getAudioTracks()[0]?.addEventListener('ended', () => {
				if (stream === s) {
					stopTuner();
					errorText = 'Microphone disconnected. Reconnect and start again.';
				}
			}, {once: true});
			audioCtx = new AudioContext();
			const source = audioCtx.createMediaStreamSource(stream);
			analyser = audioCtx.createAnalyser();
			analyser.fftSize = 2048;
			source.connect(analyser);
			listening = true;
			updatePitch();
		} catch {
			stopTuner();
			errorText = 'Microphone permission was denied or no microphone was found.';
		} finally {
			starting = false;
		}
	}

	function stopTuner() {
		listening = false;
		lastSpokenNote = spokenStatus = '';
		noteName = swara = '—';
		octave = '';
		freq = cents = 0;
		if (rafId) cancelAnimationFrame(rafId);
		stream?.getTracks().forEach((t) => t.stop());
		stream = null;
		void audioCtx?.close();
		audioCtx = null;
		analyser = null;
	}

	const inTune = $derived(listening && freq > 0 && Math.abs(cents) <= 5);
	const gaugePercent = $derived(50 + cents);

	$effect(() => {
		return () => {
			destroyed = true;
			stopTuner();
		};
	});
</script>

<svelte:head>
	<title>Chromatic Pitch Tuner — Swara Studio Tools</title>
</svelte:head>

<main class="tool-wrap">
	<header class="head">
		<a class="back-link" href={`${base}/tools/`}>← Back to Tools</a>
		<h1>Chromatic Pitch Tuner</h1>
		<p class="lead">Real-time microphone tuner displaying Western notes, Indian Sargam swaras, Hz, and cents accuracy.</p>
	</header>

	{#if errorText}<p class="msg err" role="alert">{errorText}</p>{/if}

	<section class="tuner-card" class:in-tune={inTune}>
		<span class="sr-only" aria-live="polite">{spokenStatus}</span>
		<div class="note-display">
			<span class="big-note">{noteName}<sup>{octave}</sup></span>
			<span class="swara-pill">{swara}</span>
		</div>

		<p class="hz-readout">
			{#if freq > 0}
				<strong>{freq.toFixed(1)} Hz</strong> • {cents > 0 ? `+${cents}` : cents} cents
				{#if inTune}<span class="tuned-tag">In Tune</span>{/if}
			{:else}
				{listening ? 'Play a note or sing into your microphone…' : 'Press Start Microphone to begin tuning.'}
			{/if}
		</p>

		<div class="gauge" role="img" aria-label={`Tuning offset ${cents} cents`}>
			<div class="gauge-center"></div>
			<div class="gauge-needle" style={`left: ${gaugePercent}%`}></div>
		</div>
		<div class="gauge-labels">
			<span>-50¢ Flat</span>
			<span>0¢ In Tune</span>
			<span>+50¢ Sharp</span>
		</div>

		<div class="controls">
			{#if !listening}
				<button type="button" class="btn btn-primary" disabled={starting} onclick={() => void startTuner()}>Start Microphone</button>
			{:else}
				<button type="button" class="btn" onclick={stopTuner}>Stop Microphone</button>
			{/if}
		</div>
	</section>

	<section class="settings-card">
		<label class="field">
			<span>Reference A4: <strong>{a4Ref} Hz</strong></span>
			<input type="range" min="432" max="446" step="1" bind:value={a4Ref} />
		</label>
		<label class="field">
			<span>Tonic Sa</span>
			<select bind:value={sargamRoot}>
				{#each WESTERN_NAMES as name, i (name)}
					<option value={i}>{name}</option>
				{/each}
			</select>
		</label>
	</section>
</main>

<style>
	.tool-wrap { max-width: 760px; margin: 0 auto; padding: 2rem 1.25rem 3.5rem; display: flex; flex-direction: column; gap: 1.4rem; }
	.back-link { color: var(--accent); text-decoration: none; font-weight: 600; font-size: 0.9rem; }
	h1 { margin: 0.25rem 0 0.35rem; }
	.lead { margin: 0; color: var(--text-muted); }
	.msg.err { margin: 0; padding: 0.75rem 1rem; border-radius: 10px; background: var(--bg-panel); border: 1px solid #ef4444; color: #fca5a5; }
	.tuner-card { background: var(--bg-panel); border: 2px solid var(--border); border-radius: 20px; padding: 2.2rem 1.5rem; display: flex; flex-direction: column; align-items: center; gap: 1.1rem; transition: border-color 0.2s; }
	.tuner-card.in-tune { border-color: #22c55e; }
	.note-display { display: flex; align-items: center; gap: 0.9rem; }
	.big-note { font-size: clamp(3.5rem, 10vw, 5.5rem); font-weight: 800; line-height: 1; }
	.big-note sup { font-size: 0.42em; color: var(--text-muted); margin-left: 0.08em; }
	.swara-pill { padding: 0.35rem 0.85rem; border-radius: 999px; background: var(--bg-input); border: 1px solid var(--border); color: var(--accent); font-weight: 700; font-size: 1.1rem; }
	.hz-readout { margin: 0; color: var(--text-muted); font-size: 1.05rem; }
	.tuned-tag { margin-left: 0.6rem; color: #4ade80; font-weight: 700; }
	.gauge { position: relative; width: 100%; max-width: 480px; height: 18px; border-radius: 999px; background: var(--bg-input); border: 1px solid var(--border); overflow: hidden; }
	.gauge-center { position: absolute; left: 50%; top: 0; bottom: 0; width: 12px; transform: translateX(-50%); background: rgba(34, 197, 94, 0.3); }
	.gauge-needle { position: absolute; top: 0; bottom: 0; width: 4px; transform: translateX(-50%); background: var(--accent); border-radius: 2px; transition: left 0.08s linear; }
	.tuner-card.in-tune .gauge-needle { background: #22c55e; }
	.gauge-labels { width: 100%; max-width: 480px; display: flex; justify-content: space-between; font-size: 0.8rem; color: var(--text-muted); }
	.controls { margin-top: 0.5rem; }
	.settings-card { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 16px; padding: 1.25rem; display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem; }
	.field { display: flex; flex-direction: column; gap: 0.4rem; }
</style>
