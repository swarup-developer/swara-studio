<script lang="ts">
	import { replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { getContext, untrack } from 'svelte';
	import { base } from '$app/paths';
	import {
		StudioAudioEngine, performanceNotes,
		INSTRUMENT_CATALOG,
		ROOM_PRESETS,
		renderEventsToWav,
		type RoomPreset
	} from '$lib/audio';
	import {
		parseScore,
		clampMidi,
		midiToWestern,
		midiToSargam,
		eventsToNotationText,
		analyzePastedNotes,
		DEMO_PRESETS
	} from '$lib/parser';
	import { exportEventsToMidi, parseMidiBuffer, parseMusicXmlText } from '$lib/midi';
	import PianoKeyboard from '$lib/components/PianoKeyboard.svelte';
	import WaterfallCanvas from '$lib/components/WaterfallCanvas.svelte';
	import NoteTimeline from '$lib/components/NoteTimeline.svelte';

	type StudioTab = 'compose' | 'mix' | 'timeline';

	const INSTRUMENT_IDS = Object.keys(INSTRUMENT_CATALOG);
	const DEMO_ITEMS = [
		{ id: 'morning-raag', label: 'Morning Raag (Sargam)' },
		{ id: 'midnight-grand', label: 'Midnight Grand (Piano)' },
		{ id: 'bollywood-masti', label: 'Bollywood Masti (Sargam Piano)' },
		{ id: 'hollywood-theme', label: 'Cinematic Theme (Piano)' },
		{ id: 'acoustic-breeze', label: 'Acoustic Breeze (Guitar)' },
		{ id: 'bansuri-calm', label: 'Evening Flute (Bansuri)' }
	];
	const TONIC_OPTIONS = [
		{ midi: 60, label: 'C4 (White 1)' },
		{ midi: 61, label: 'C#4 (Black 1)' },
		{ midi: 62, label: 'D4 (White 2)' },
		{ midi: 63, label: 'D#4 (Black 2)' },
		{ midi: 64, label: 'E4 (White 3)' },
		{ midi: 65, label: 'F4 (White 4)' },
		{ midi: 66, label: 'F#4 (Black 3)' },
		{ midi: 67, label: 'G4 (White 5)' },
		{ midi: 68, label: 'G#4 (Black 4)' },
		{ midi: 69, label: 'A4 (White 6)' },
		{ midi: 70, label: 'A#4 (Black 5)' },
		{ midi: 71, label: 'B4 (White 7)' }
	];
	const QUICK_CHORDS = [
		{ label: 'C Major', token: '[C4 E4 G4]:2' },
		{ label: 'A Minor', token: '[A3 C4 E4]:2' },
		{ label: 'F Major', token: '[F3 A3 C4]:2' },
		{ label: 'G Major', token: '[G3 B3 D4]:2' },
		{ label: 'Sa-Ga-Pa', token: '[Sa Ga Pa]:2' }
	];

	const audio = new StudioAudioEngine();
	const account = getContext<() => string | undefined>('studio-account');
	let project = $state<{ id: string; title: string } | null>(null);
	let cloudBusy = $state(false);
	let loadError = $state('');
	let scoreRevision = 0;
	let importRequest = 0;
	let projectRevision = 0;
	function detachProject() {
		importRequest++;
		projectRevision++;
		scoreRevision++;
		loadError = '';
		project = null;
		if (location.hash || new URL(location.href).searchParams.has('project')) {
			const url = new URL(location.href);
			url.hash = '';
			url.searchParams.delete('project');
			replaceState(url, page.state);
		}
	}

	let activeTab = $state<StudioTab>('compose');
	let hydrated = $state(false);
	let notes = $state(DEMO_PRESETS['morning-raag'].notes);
	let bpm = $state(DEMO_PRESETS['morning-raag'].bpm);
	let sargamRootMidi = $state(60);
	let transpose = $state(0);
	let reverbPct = $state(16);
	let volumePct = $state(85);
	let stereoPct = $state(65);
	let roomPreset = $state<RoomPreset>('room');
	let autoAccomp = $state(false);
	let instrumentId = $state('splendid-grand');
	let instrumentState = $state<'idle' | 'loading' | 'ready' | 'fallback'>('idle');
	let labelMode = $state<'western' | 'sargam' | 'both'>('western');
	let srAlerts = $state(true);
	let audibleScrub = $state(true);
	let loop = $state(false);
	let humanize = $state(true);
	let sustain = $state(true);
	let metronome = $state(false);

	let playing = $state(false);
	let preparing = $state(false);
	let playGeneration = 0;
	let paused = $state(false);
	let currentBeat = $state(0);
	let stepIndex = $state(-1);
	let nowPlaying = $state('—');
	let announcement = $state('');
	let visualStatus = $state('');
	let activeNotes = $state<Set<number>>(new Set());
	let selectedDemo = $state('morning-raag');
	let midiFileInput: HTMLInputElement | undefined = $state();
	let shortcutsDialog: HTMLDialogElement | undefined = $state();
	let shareDialog: HTMLDialogElement | undefined = $state();
	let shareUrl = $state('');
	let shareStatus = $state('');
	let currentTheme = $state('dark');

	// Process -> Build MIDI -> Ready to Play workflow
	let processedReady = $state(false);
	let processedMidiBlob = $state<Blob | null>(null);
	let processedMidiBytes = $state(0);
	let processedSignature = $state('');
	let processedSummary = $state('');
	let processStatus = $state('Click "Process & Build MIDI" to prepare your song for playback.');

	const parsed = $derived(parseScore(notes, 4, sargamRootMidi));
	const currentInstrument = $derived(INSTRUMENT_CATALOG[instrumentId] ?? INSTRUMENT_CATALOG['splendid-grand']);
	const currentSignature = $derived(`${notes}|${sargamRootMidi}`);

	// Transport changes keep the score and playhead. Discard scheduled
	// notes in the lookahead window and invalidate the downloadable MIDI.
	$effect(() => {
		void bpm;
		void transpose;
		void instrumentId;
		untrack(() => {
			if (!processedReady || processedSignature !== currentSignature) return;
			processedMidiBlob = null; // Rebuild lazily when downloading during a tempo change.
			if (playing) seekToBeat(currentBeat);
		});
	});

	$effect(() => {
		const sig = currentSignature;
		if (processedReady && sig !== processedSignature) {
			stopPlayback();
			processedReady = false;
			processedMidiBlob = null;
			processStatus = 'Notes changed — click "Process & Build MIDI" again to update.';
		}
	});

	let lastTickAudioTime = 0;
	let nextEventIdx = 0;
	let lastMetroBeat = -1;
	let timerId: ReturnType<typeof setInterval> | null = null;
	let rafId: number | null = null;
	let parseAnnounceTimer: ReturnType<typeof setTimeout> | null = null;
	const scheduledTimeouts = new Set<ReturnType<typeof setTimeout>>();
	const noteExpiry = new Map<number, number>();

	function announce(msg: string) {
		visualStatus = msg;
		if (!srAlerts) return;
		announcement = '';
		requestAnimationFrame(() => {
			announcement = msg;
		});
	}

	function clearScheduledTimeouts() {
		for (const id of scheduledTimeouts) clearTimeout(id);
		scheduledTimeouts.clear();
	}

	function highlightNote(midi: number, ms = 500) {
		noteExpiry.set(midi, performance.now() + ms);
		activeNotes = new Set(noteExpiry.keys());
		if (!rafId) startRenderLoop();
	}

	function startRenderLoop() {
		const frame = () => {
			const now = performance.now();
			let changed = false;
			for (const [m, exp] of noteExpiry.entries()) {
				if (now >= exp) {
					noteExpiry.delete(m);
					changed = true;
				}
			}
			if (changed) activeNotes = new Set(noteExpiry.keys());
			if (playing || noteExpiry.size > 0) {
				rafId = requestAnimationFrame(frame);
			} else {
				rafId = null;
			}
		};
		rafId = requestAnimationFrame(frame);
	}

	function playMetronomeClick(accent: boolean) {
		const ctx = audio.ensureContext();
		const now = ctx.currentTime;
		const osc = ctx.createOscillator();
		const gain = ctx.createGain();
		osc.type = 'triangle';
		osc.frequency.setValueAtTime(accent ? 1050 : 780, now);
		gain.gain.setValueAtTime(accent ? 0.16 : 0.1, now);
		gain.gain.exponentialRampToValueAtTime(0.001, now + 0.055);
		osc.connect(gain);
		gain.connect(ctx.destination);
		osc.start(now);
		osc.stop(now + 0.06);
	}

	async function selectInstrument(id: string, forceRetry = false) {
		const safeId = Object.prototype.hasOwnProperty.call(INSTRUMENT_CATALOG, id) ? id : 'splendid-grand';
		if (playing || preparing || paused) stopPlayback();
		instrumentId = safeId;
		audio.ensureContext();
		await audio.selectInstrument(safeId, forceRetry);
	}

	function loadDemo(key: string) {
		if (!key || !(key in DEMO_PRESETS)) return;
		const preset = DEMO_PRESETS[key];
		stopPlayback();
		detachProject();
		selectedDemo = key;
		notes = preset.notes;
		bpm = preset.bpm;
		void selectInstrument(preset.instrument);
		announce(`Loaded ${key.replace('-', ' ')} melody. Press Play to listen.`);
	}

	async function ensureInstrumentReady(): Promise<boolean> {
		const ctx = audio.ensureContext();
		await ctx.resume();
		if (audio.currentId !== instrumentId || !audio.hasLoaded(instrumentId)) {
			await audio.selectInstrument(instrumentId, true);
		}
		if (!audio.hasLoaded(instrumentId)) {
			processStatus = `Could not load ${currentInstrument.label} recordings. Check your connection and try again.`;
			announce(processStatus);
			return false;
		}
		return true;
	}

	async function handlePlayKey(midi: number) {
		if (!(await ensureInstrumentReady())) return;
		audio.playNote(midi, { duration: 0.75, velocity: 0.85 });
		highlightNote(midi, 650);
		nowPlaying = `${midiToWestern(midi)} (${midiToSargam(midi, sargamRootMidi)})`;
	}

	async function auditionEvent(idx: number) {
		const ev = parsed.events[idx];
		if (!ev) return;
		stepIndex = idx;
		const secPerBeat = 60 / bpm;
		const dur = ev.durationBeats * secPerBeat;
		const playAudio = audibleScrub && (await ensureInstrumentReady());
		if (stepIndex !== idx || parsed.events[idx] !== ev) return;
		if (playAudio) {
			for (const m of ev.midi) {
				const shifted = clampMidi(m + transpose);
				audio.playNote(shifted, { duration: dur, velocity: ev.velocity });
			}
		}
		for (const m of ev.midi) highlightNote(clampMidi(m + transpose), dur * 1000);
		const label = `${ev.label} (${ev.midi.map((m) => midiToWestern(clampMidi(m + transpose))).join(', ')})`;
		nowPlaying = label;
		announce(`Event ${idx + 1}: ${label}`);
	}

	function seekToBeat(beat: number) {
		const clamped = Math.max(0, Math.min(parsed.totalBeats, beat));
		currentBeat = clamped;
		lastMetroBeat = Math.ceil(clamped) - 1;
		noteExpiry.clear();
		activeNotes = new Set();
		nowPlaying = '—';
		nextEventIdx = parsed.events.findIndex((ev) => ev.startBeat + ev.durationBeats > clamped);
		if (nextEventIdx === -1) nextEventIdx = parsed.events.length;
		clearScheduledTimeouts();
		audio.stopAll();
		if (playing && audio.ctx) {
			lastTickAudioTime = audio.ctx.currentTime;
		}
	}

	function processAndBuildMidi(): boolean {
		if (parsed.events.length === 0) {
			processedReady = false;
			processedMidiBlob = null;
			processStatus = 'No playable notes found. Enter Western (C4 D4 E4) or Sargam (Sa Re Ga Ma) notes first.';
			announce(processStatus);
			return false;
		}
		let blob: Blob;
		try {
			blob = exportEventsToMidi(parsed.events, bpm, transpose, parsed.totalBeats, instrumentId === 'drum-kit');
		} catch (error) {
			processedReady = false;
			processedMidiBlob = null;
			processStatus = error instanceof Error ? error.message : 'Could not build MIDI.';
			announce(processStatus);
			return false;
		}
		processedMidiBlob = blob;
		processedMidiBytes = blob.size;
		processedSignature = currentSignature;
		processedReady = true;
		processedSummary = `${parsed.events.length} events • ${parsed.totalBeats.toFixed(1)} beats • MIDI ready (${blob.size} bytes)`;
		processStatus = `Ready! ${processedSummary}`;
		announce(`Processed and built MIDI. ${processedSummary}. Press Play to listen.`);
		return true;
	}

	async function togglePlayPause() {
		if (playing) {
			playing = false;
			paused = true;
			if (timerId) clearInterval(timerId);
			timerId = null;
			seekToBeat(currentBeat);
			processStatus = 'Playback paused.';
			announce(`Paused at beat ${currentBeat.toFixed(1)}`);
			return;
		}
		if (!processedReady) {
			const ok = processAndBuildMidi();
			if (!ok) return;
		}
		let ctx: AudioContext;
		const generation = ++playGeneration;
		preparing = true;
		processStatus = `Loading ${currentInstrument.label} recordings…`;
		try {
			ctx = audio.ensureContext();
			const ready = await ensureInstrumentReady();
			if (generation !== playGeneration) return;
			if (!ready) { preparing = false; return; }
		} catch { if (generation === playGeneration) { preparing = false; processStatus = "Unable to start audio. Please retry."; } return; }
		preparing = false;
		if (generation !== playGeneration) return;
		seekToBeat(currentBeat >= parsed.totalBeats ? 0 : currentBeat);
		paused = false;
		playing = true;
		processStatus = "Playing recorded notes.";
		lastTickAudioTime = ctx.currentTime;
		announce(`Playing at ${bpm} BPM on ${currentInstrument.label}`);

		if (timerId) clearInterval(timerId);
		timerId = setInterval(schedulerTick, 25);
		schedulerTick();
		if (!rafId) startRenderLoop();
	}

	function stopPlayback() {
		playGeneration++;
		preparing = false;
		playing = false;
		paused = false;
		if (timerId) clearInterval(timerId);
		timerId = null;
		clearScheduledTimeouts();
		audio.stopAll();
		currentBeat = 0;
		nextEventIdx = 0;
		lastMetroBeat = -1;
		stepIndex = -1;
		nowPlaying = '—';
		noteExpiry.clear();
		activeNotes = new Set();
		processStatus = 'Playback stopped.';
		announce(processStatus);
	}

	function schedulerTick() {
		if (!playing || !audio.ctx) return;
		const ctx = audio.ctx;
		const now = ctx.currentTime;
		const secPerBeat = 60 / bpm;

		const deltaSec = Math.max(0, now - lastTickAudioTime);
		lastTickAudioTime = now;
		currentBeat += deltaSec / secPerBeat;

		if (currentBeat >= parsed.totalBeats) {
			if (!loop || parsed.totalBeats <= 0) {
				stopPlayback();
				return;
			}
			seekToBeat(currentBeat % parsed.totalBeats);
			lastMetroBeat = -1;
		}
		const wholeBeat = Math.floor(currentBeat);
		if (metronome && wholeBeat > lastMetroBeat && wholeBeat < parsed.totalBeats) {
			lastMetroBeat = wholeBeat;
			playMetronomeClick(wholeBeat % 4 === 0);
		}

		const lookaheadBeats = 0.16 / secPerBeat;
		while (nextEventIdx < parsed.events.length) {
			const ev = parsed.events[nextEventIdx];
			if (ev.startBeat > currentBeat + lookaheadBeats) break;

			const offsetSec = Math.max(0, (ev.startBeat - currentBeat) * secPerBeat);
			const eventTime = now + offsetSec;
			const elapsed = Math.max(0, currentBeat - ev.startBeat) * secPerBeat;
			const idx = nextEventIdx;
			const scheduled = performanceNotes(ev, secPerBeat, transpose, {humanize, autoAccomp}, elapsed);
			if (!scheduled.length) {
				nextEventIdx++;
				continue;
			}
			for (const n of scheduled) {
				const shifted = n.note;
				const dur = n.duration;
				const when = Math.max(now, eventTime + n.offset);
				audio.playNote(shifted, {time: when, duration: dur, velocity: n.velocity});

				const delayMs = Math.max(0, (when - now) * 1000);
				const tId = setTimeout(() => {
					scheduledTimeouts.delete(tId);
					if (!playing) return;
					highlightNote(shifted, dur * 950);
					nowPlaying = `${ev.label} (${midiToWestern(shifted)})`;
				}, delayMs);
				scheduledTimeouts.add(tId);
			}

			const rowDelay = Math.max(0, offsetSec * 1000);
			const rowTid = setTimeout(() => {
				scheduledTimeouts.delete(rowTid);
				if (playing) stepIndex = idx;
			}, rowDelay);
			scheduledTimeouts.add(rowTid);

			nextEventIdx += 1;
		}
	}

	function applyPastedSong(raw: string): void {
		const result = analyzePastedNotes(raw);
		if (result.kind === 'drum') {
			if (result.bpm) bpm = result.bpm;
			void selectInstrument('drum-kit');
			return;
		}
		if (result.kind === 'empty' || result.noteCount === 0) {
			announce('No playable notes found in the pasted text. Paste Western (C4 D4), Sargam (Sa Re Ga) or numbered (1 2 3) notes.');
			return;
		}
		stopPlayback();
		detachProject();
		notes = result.text;
		if (result.bpm) bpm = result.bpm;
		scoreRevision++;
		importRequest++;
		processedReady = false;
		processedMidiBlob = null;
		if (instrumentId !== 'splendid-grand') {
			instrumentId = 'splendid-grand';
			void audio.selectInstrument('splendid-grand');
		}
		const label = result.kind === 'numbered' ? 'numbered (1-7)' : result.kind === 'sargam' ? 'Indian Sargam' : 'Western';
		processStatus = `Detected ${label} notes (${result.noteCount} notes${result.bpm ? `, ${result.bpm} BPM` : ''}) — converted to piano. Press Play to listen.`;
		announce(processStatus);
	}

	async function pasteFromClipboard(): Promise<void> {
		try {
			const text = await navigator.clipboard.readText();
			applyPastedSong(text);
		} catch {
			announce('Clipboard access was blocked. Click the notes editor and press Ctrl+V to paste.');
			document.getElementById('note-input')?.focus();
		}
	}

	function insertChord(token: string) {
		scoreRevision++;
		importRequest++;
		const sep = notes.length > 0 && !notes.endsWith(' ') && !notes.endsWith('\n') ? ' ' : '';
		notes = `${notes}${sep}${token}`;
		announce(`Inserted ${token}`);
	}

	async function handleImportFile(file: File) {
		const request = ++importRequest;
		try {
			if (file.size > 5_000_000) throw new Error('Music file exceeds the 5 MB import limit.');
			if (/\.(xml|musicxml)$/i.test(file.name)) {
				const text = await file.text();
				if (request !== importRequest) return;
				const imported = parseMusicXmlText(text);
				if (imported.events.length === 0) {
					announce('MusicXML file contained no playable notes.');
					return;
				}
				stopPlayback();
				detachProject();
				notes = `# Imported from ${file.name}\n` + eventsToNotationText(imported.events, imported.totalBeats);
				announce(`Imported ${imported.events.length} MusicXML events from ${file.name}.`);
				return;
			}
			const buf = await file.arrayBuffer();
			if (request !== importRequest) return;
			const imported = parseMidiBuffer(buf);
			if (imported.events.length === 0) {
				announce('MIDI file contained no playable notes.');
				return;
			}
			stopPlayback();
			bpm = imported.bpm;
			if (imported.percussion) instrumentId = 'drum-kit';
			else if (instrumentId === 'drum-kit') instrumentId = 'splendid-grand';
			detachProject();
			notes = `# Imported from ${file.name}\n` + eventsToNotationText(imported.events, imported.totalBeats);
			announce(`Imported ${imported.events.length} MIDI events from ${file.name} at ${imported.bpm} BPM.`);
		} catch (err) {
			if (request === importRequest) announce(err instanceof Error ? err.message : 'Failed to read music file.');
		}
	}

	function onMidiDrop(e: DragEvent) {
		e.preventDefault();
		const file = e.dataTransfer?.files?.[0];
		if (file && /\.(midi?|xml|musicxml)$/i.test(file.name)) {
			void handleImportFile(file);
		}
	}

	function downloadBlob(blob: Blob, filename: string) {
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = filename;
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}

	function exportMidi() {
		if (!processedMidiBlob && !processAndBuildMidi()) return;
		if (playing) processStatus = 'Playing recorded notes.';
		else if (paused) processStatus = 'Playback paused.';
		const blob = processedMidiBlob;
		if (!blob) return;
		downloadBlob(blob, 'swara-studio-composition.mid');
		announce('Downloaded MIDI file.');
	}

	function exportTxt() {
		downloadBlob(new Blob([notes], { type: 'text/plain;charset=utf-8' }), 'swara-studio-notes.txt');
		announce('Exported notes text file.');
	}

	async function exportWav() {
		if (!processedReady && !processAndBuildMidi()) return;
		announce('Rendering WAV audio file…');
		try {
			const wav = await renderEventsToWav(parsed.events, bpm, transpose, {
				reverbMix: reverbPct / 100,
				stereoWidth: stereoPct / 100,
				volume: volumePct / 100, autoAccomp, humanize, totalBeats: parsed.totalBeats,
				instrumentId, room: roomPreset, onProgress: announce,
				sustain
			});
			downloadBlob(wav, 'swara-studio-composition.wav');
			announce('Downloaded WAV audio file.');
		} catch (err) {
			announce(err instanceof Error ? err.message : 'Could not render WAV audio.');
		}
	}

	function openShareDialog() {
		try {
			const payload = btoa(
				unescape(
					encodeURIComponent(
						JSON.stringify({ n: notes, b: bpm, i: instrumentId, t: transpose, r: sargamRootMidi })
					)
				)
			);
			shareUrl = `${location.origin}${location.pathname}#score=${payload}`;
			shareStatus = '';
			shareDialog?.showModal();
		} catch {
			shareStatus = 'Could not generate share link.';
			shareDialog?.showModal();
		}
	}

	async function copyShareLink() {
		try {
			if (navigator.clipboard?.writeText) {
				await navigator.clipboard.writeText(shareUrl);
				shareStatus = 'Link copied to clipboard!';
				announce(shareStatus);
				return;
			}
		} catch {
			// Fall back to execCommand below
		}
		try {
			const el = document.getElementById('share-url-input') as HTMLInputElement | null;
			if (el) {
				el.focus();
				el.select();
				document.execCommand('copy');
				shareStatus = 'Link copied!';
				announce(shareStatus);
				return;
			}
		} catch {
			// ignore
		}
		shareStatus = 'Select the link above and press Ctrl+C to copy.';
	}

	function localKey() {
		const name = account();
		if (!name) throw new Error('Sign in first.');
		return `swara-saved-score:${encodeURIComponent(name)}`;
	}

	function saveLocal() {
		try {
			localStorage.setItem(
				localKey(),
				JSON.stringify({ notes, bpm, transpose, sargamRootMidi, instrument: instrumentId })
			);
			announce('Composition saved locally in your browser.');
		} catch {
			announce('Could not save locally.');
		}
	}

	async function openProject(id: string) {
		const revision = scoreRevision;
		cloudBusy = true;
		try {
			const res = await fetch(`${base}/api/projects`, { cache: 'no-store' });
			if (!res.ok) throw new Error();
			const rows = await res.json();
			const row = rows.find((item: {id: string}) => item.id === id);
			if (!row) throw new Error();
			if (revision !== scoreRevision) return;
			stopPlayback();
			notes = row.notes;
			project = {id: row.id, title: row.title};
			bpm = row.bpm;
			transpose = row.transpose ?? 0;
			sargamRootMidi = row.sargam_root;
			instrumentId = row.instrument;
			processStatus = `Opened ${row.title}.`;
		} catch {
			loadError = 'Could not open the cloud project. Return to Profile and try again.';
		} finally {
			cloudBusy = false;
		}
	}

	async function saveToCloud() {
		if (cloudBusy || !account()) return;
		const revision = projectRevision;
		if (!notes.trim()) {
			announce('Add some notes before saving to your cloud account.');
			return;
		}
		const title = prompt(project ? 'Update cloud project:' : 'Name this cloud project:', project?.title ?? 'My Swara Melody')?.trim();
		if (!title) return;
		cloudBusy = true;
		try {
			const res = await fetch(`${base}/api/projects`, {
				method: 'POST',
				credentials: 'same-origin',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					id: project?.id,
					title,
					notes: notes.trim(),
					instrument: instrumentId,
					bpm,
					sargam_root: sargamRootMidi,
					transpose
				})
			});
			const data = await res.json().catch(() => ({}));
			if (!res.ok) {
				announce(data.error ?? 'Could not save project to cloud.');
				return;
			}
			if (!data.id) throw new Error('Missing project ID');
			if (revision === projectRevision) {
				project = {id: data.id, title};
				const url = new URL(location.href);
				url.hash = '';
				url.searchParams.set('project', data.id);
				replaceState(url, page.state);
			}
			announce(`Saved "${title}" to your cloud account. View it anytime on your Profile page.`);
		} catch {
			announce('Network error while saving to cloud.');
		} finally {
			cloudBusy = false;
		}
	}

	function loadLocal() {
		try {
			const raw = localStorage.getItem(localKey());
			if (!raw) {
				announce('No saved composition found.');
				return;
			}
			const data = JSON.parse(raw) as {
				notes?: string;
				bpm?: number;
				transpose?: number;
				sargamRootMidi?: number;
				instrument?: string;
			};
			stopPlayback();
			if (typeof data.notes !== 'string' || data.notes.length > 100_000) throw new Error('Invalid saved notes.');
			detachProject();
			notes = data.notes;
			bpm = typeof data.bpm === 'number' && Number.isFinite(data.bpm) ? Math.max(40, Math.min(240, data.bpm)) : 110;
			transpose = typeof data.transpose === 'number' && Number.isFinite(data.transpose) ? Math.max(-12, Math.min(12, Math.round(data.transpose))) : 0;
			if (typeof data.sargamRootMidi === 'number' && Number.isFinite(data.sargamRootMidi)) sargamRootMidi = Math.max(21, Math.min(108, Math.round(data.sargamRootMidi)));
			if (typeof data.instrument === 'string' && Object.prototype.hasOwnProperty.call(INSTRUMENT_CATALOG, data.instrument)) {
				void selectInstrument(data.instrument);
			}
			announce('Loaded saved composition.');
		} catch {
			announce('Saved composition data could not be loaded.');
		}
	}

	$effect(() => {
		audio.sustain = sustain;
	});
	$effect(() => {
		audio.setVolume(volumePct / 100);
	});
	$effect(() => {
		audio.setReverb(reverbPct / 100);
	});
	$effect(() => {
		audio.stereoWidth = stereoPct / 100;
	});
	$effect(() => {
		audio.setRoom(roomPreset);
	});

	$effect(() => {
		const count = parsed.events.length;
		const beats = parsed.totalBeats;
		if (!hydrated) return;
		if (parseAnnounceTimer) clearTimeout(parseAnnounceTimer);
		parseAnnounceTimer = setTimeout(() => {
			if (parsed.unknown.length > 0) {
				announce(`${count} events, ${beats.toFixed(1)} beats. ${parsed.unknown.length} unrecognized tokens.`);
			}
		}, 900);
	});

	let studioInitDone = false;
	$effect(() => {
		if (!studioInitDone) {
			studioInitDone = true;
			audio.onStatus = (kind, message) => {
				instrumentState = kind;
				announce(message);
			};
			currentTheme = document.documentElement.dataset.theme ?? 'dark';

			if (location.hash.startsWith('#score=')) {
				try {
					if (location.hash.length > 600_000) throw new Error('Shared score too large.');
					const raw = decodeURIComponent(escape(atob(location.hash.slice(7))));
					const data = JSON.parse(raw) as { n?: string; b?: number; i?: string; t?: number; r?: number };
					if (typeof data.n !== 'string' || data.n.length > 100_000) throw new Error('Invalid score.');
					notes = data.n;
					if (typeof data.b === 'number') bpm = Math.max(40, Math.min(240, Math.round(data.b)));
					if (typeof data.t === 'number') transpose = Math.max(-12, Math.min(12, Math.round(data.t)));
					if (typeof data.r === 'number' && Number.isFinite(data.r)) sargamRootMidi = Math.max(21, Math.min(108, Math.round(data.r)));
					if (typeof data.i === 'string' && Object.prototype.hasOwnProperty.call(INSTRUMENT_CATALOG, data.i)) instrumentId = data.i;
				} catch {
					loadError = 'This shared score is invalid or too large. Ask for a new link.';
				}
			} else {
				const id = new URL(location.href).searchParams.get('project');
				if (id) untrack(() => void openProject(id));
			}
			hydrated = true;
			// Preload the piano recordings in the background so the first Play starts instantly.
			void audio.selectInstrument(instrumentId);
		}

		const themeObserver = new MutationObserver(() => {
			currentTheme = document.documentElement.dataset.theme ?? 'dark';
		});
		themeObserver.observe(document.documentElement, {
			attributes: true,
			attributeFilter: ['data-theme']
		});

		const onKeydown = (e: KeyboardEvent) => {
			const tag = (document.activeElement as HTMLElement | null)?.tagName;
			const inEditor = tag === 'TEXTAREA' || tag === 'INPUT' || tag === 'SELECT';
			if (shortcutsDialog?.open || shareDialog?.open) return;
			if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
				e.preventDefault();
				void togglePlayPause();
				return;
			}
			if (e.key === 'Escape') {
				stopPlayback();
				return;
			}
			if (e.code === 'Space' && !inEditor && tag !== 'BUTTON' && tag !== 'SUMMARY') {
				e.preventDefault();
				void togglePlayPause();
				return;
			}
			if (e.altKey && tag !== 'SELECT' && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
				e.preventDefault();
				transpose = Math.max(-12, Math.min(12, transpose + (e.key === 'ArrowUp' ? 1 : -1)));
				announce(`Transpose ${transpose} semitones`);
				return;
			}
			if (e.altKey && e.shiftKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
				e.preventDefault();
				bpm = Math.max(40, Math.min(240, bpm + (e.key === 'ArrowRight' ? 5 : -5)));
				announce(`Tempo ${bpm} BPM`);
				return;
			}
			if (e.altKey && /^[1-8]$/.test(e.key)) {
				e.preventDefault();
				const id = INSTRUMENT_IDS[parseInt(e.key, 10) - 1];
				if (id) void selectInstrument(id);
			}
		};
		window.addEventListener('keydown', onKeydown);
		return () => {
			projectRevision++;
			scoreRevision++;
			importRequest++;
			themeObserver.disconnect();
			window.removeEventListener('keydown', onKeydown);
			if (timerId) clearInterval(timerId);
			playGeneration++;
			audio.stopAll();
			void audio.ctx?.close();
			if (rafId) cancelAnimationFrame(rafId);
			if (parseAnnounceTimer) clearTimeout(parseAnnounceTimer);
			clearScheduledTimeouts();
		};
	});
</script>

<svelte:head>
	<title>Studio — Swara Studio</title>
</svelte:head>

<div class="sr-only" aria-live="polite" aria-atomic="true">{announcement}</div>

<main class="studio-shell">
	{#if loadError}<p role="alert">{loadError}</p>{/if}
	{#if cloudBusy}<p role="status">Syncing cloud project…</p>{/if}
	<!-- Always-visible compact Transport + Quick Instrument Bar -->
	<section class="transport-bar" aria-label="Studio playback bar">
		<div class="tb-left">
			<button
				type="button"
				class={['btn', !processedReady ? 'btn-primary' : 'btn-secondary']}
				onclick={() => processAndBuildMidi()}
			>
				{processedReady ? 'Rebuild MIDI' : 'Process & Build MIDI'}
			</button>

			<button type="button" class="btn btn-primary" disabled={preparing} onclick={() => void togglePlayPause()}>
					{preparing ? 'Loading recordings...' : playing ? 'Pause' : paused ? 'Resume' : 'Play'}
				</button>
				<button type="button" class="btn" onclick={stopPlayback}>Stop</button>
				{#if processedReady}
				<button type="button" class="btn btn-secondary" onclick={exportMidi}>{processedMidiBlob ? `MIDI (${processedMidiBytes}B)` : 'Download MIDI'}</button>
				<button type="button" class="btn btn-secondary" onclick={openShareDialog}>Share</button>
			{/if}

			<div class="now-chip">
				<span class="muted">Now:</span> <strong>{nowPlaying}</strong>
			</div>
		</div>

		<div class="tb-right">
			<label class="inline-ctrl">
				<span>Active Instrument</span>
				<select
					bind:value={instrumentId}
					onchange={(e) => void selectInstrument(e.currentTarget.value)}
				>
					{#each Object.entries(INSTRUMENT_CATALOG) as [id, meta] (id)}
						<option value={id}>{meta.label}</option>
					{/each}
				</select>
			</label>
			<span class={['badge', instrumentState === 'ready' && 'ready', instrumentState === 'loading' && 'loading']}>
				{instrumentState === 'ready' ? 'Ready' : instrumentState === 'loading' ? 'Loading…' : instrumentState === 'fallback' ? 'Samples unavailable' : 'Idle'}
			</span>
			{#if instrumentState === 'fallback'}
				<button type="button" class="btn btn-tiny" onclick={() => void selectInstrument(instrumentId, true)}>
					Retry
				</button>
			{/if}
			<button type="button" class="btn btn-ghost" onclick={() => shortcutsDialog?.showModal()}>
				Shortcuts
			</button>
		</div>
		<div class="playhead">
			<label class="slider-field">
				<span>Progress: {currentBeat.toFixed(1)} / {parsed.totalBeats.toFixed(1)} beats</span>
				<input
					type="range"
					disabled={!parsed.events.length}
					min="0"
					max={Math.max(1, parsed.totalBeats)}
					step="0.25"
					value={Math.min(currentBeat, Math.max(1, parsed.totalBeats))}
					oninput={(e) => seekToBeat(parseFloat((e.currentTarget as HTMLInputElement).value))}
				/>
			</label>
			<span class="tempo">{bpm} BPM</span>
			{#if metronome}
				<div class="beat-lights" aria-hidden="true">
					{#each [0, 1, 2, 3] as beat}
						<span class:current={playing && Math.floor(currentBeat) % 4 === beat}>{beat + 1}</span>
					{/each}
				</div>
			{/if}
		</div>
		{#if visualStatus}
			<div class="feedback" aria-hidden={srAlerts}>{visualStatus}</div>
		{/if}
	</section>

	<!-- Suno-style Accessible Tabs -->
	<div class="tabs-bar" role="tablist" aria-label="Studio sections">
		<button
			type="button"
			role="tab"
			aria-selected={activeTab === 'compose'}
			class={['tab-btn', activeTab === 'compose' && 'active']}
			onclick={() => (activeTab = 'compose')}
		>
			Compose &amp; Play
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeTab === 'mix'}
			class={['tab-btn', activeTab === 'mix' && 'active']}
			onclick={() => (activeTab = 'mix')}
		>
			Instruments &amp; Mix
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeTab === 'timeline'}
			class={['tab-btn', activeTab === 'timeline' && 'active']}
			onclick={() => (activeTab = 'timeline')}
		>
			Timeline &amp; Export
		</button>
	</div>

	<!-- TAB 1: Compose & Play -->
	{#if activeTab === 'compose'}
		<div class="compose-grid" role="tabpanel" aria-label="Compose and play">
			<div
				class="panel"
				role="region"
				aria-label="Note editor and MIDI or MusicXML drop zone"
				ondragover={(e) => e.preventDefault()}
				ondrop={onMidiDrop}
			>
				<div class="panel-header">
					<h2>Note Editor</h2>
					<label class="inline-ctrl">
						<span>Demo melody</span>
						<select
							bind:value={selectedDemo}
							onchange={(e) => loadDemo(e.currentTarget.value)}
						>
							{#each DEMO_ITEMS as d (d.id)}
								<option value={d.id}>{d.label}</option>
							{/each}
						</select>
					</label>
				</div>

				<div class="preset-pills" role="group" aria-label="Quick demo melodies">
					{#each DEMO_ITEMS as d (d.id)}
						<button
							type="button"
							class={['btn', 'btn-tiny', selectedDemo === d.id && 'btn-primary']}
							onclick={() => loadDemo(d.id)}
						>
							{d.label.split(' ')[0]}
						</button>
					{/each}
				</div>

				<div class="preset-pills" role="group" aria-label="Insert common chord">
					{#each QUICK_CHORDS as ch (ch.token)}
						<button type="button" class="btn btn-tiny" onclick={() => insertChord(ch.token)}>
							+ {ch.label}
						</button>
					{/each}
				</div>

				<label for="note-input">Musical notes editor</label>
				<div class="paste-row">
					<button type="button" class="btn btn-secondary" onclick={() => void pasteFromClipboard()}>
						Paste Any Song Notes → Piano
					</button>
					<span class="parse-summary">Paste Western (C4 D4), Sargam (Sa Re Ga), Hindi swaras or numbers (1 2 3). Swara detects the notes and converts them to piano.</span>
				</div>
				<textarea id="note-input" rows="7" spellcheck="false" bind:value={notes} oninput={() => { scoreRevision++; importRequest++; }} onpaste={(e) => {
					const raw = e.clipboardData?.getData('text/plain') ?? '';
					const result = analyzePastedNotes(raw);
					if (result.kind === 'drum') {
						if (result.bpm) bpm = result.bpm;
						void selectInstrument('drum-kit');
						return;
					}
					if (result.kind !== 'empty' && result.noteCount >= 4) {
						e.preventDefault();
						applyPastedSong(raw);
					}
				}}></textarea>

				<p class="parse-summary">Imported notation uses @ for a beat position and ! for the next note’s velocity.</p>
				<div class="status-row">
					<p class="parse-summary">
						{parsed.events.length} events • {parsed.totalBeats.toFixed(1)} beats
						{#if parsed.unknown.length > 0}
							• Ignored: {parsed.unknown.slice(0, 3).join(', ')}
						{/if}
					</p>
					<label class="inline-ctrl">
						<span>Sa =</span>
						<select bind:value={sargamRootMidi}>
							{#each TONIC_OPTIONS as opt (opt.midi)}
								<option value={opt.midi}>{opt.label}</option>
							{/each}
						</select>
					</label>
				</div>

				<div class="process-box" role="status">
					<p class="process-msg">{processStatus}</p>
					<div class="actions-row">
						<button type="button" class="btn btn-primary" onclick={() => processAndBuildMidi()}>
							{processedReady ? 'Rebuild MIDI' : 'Process & Build MIDI'}
						</button>
						{#if processedReady}
							<button type="button" class="btn btn-primary" onclick={() => void togglePlayPause()}>
								{preparing ? 'Loading recordings...' : playing ? 'Pause' : paused ? 'Resume' : 'Play'}
							</button>
							<button type="button" class="btn btn-secondary" onclick={openShareDialog}>
								Share Link
							</button>
						{/if}
					</div>
				</div>
			</div>

			<div class="panel">
				<div class="panel-header">
					<h2>Live Stage</h2>
					<label class="inline-ctrl">
						<span>Labels</span>
						<select bind:value={labelMode}>
							<option value="western">Western</option>
							<option value="sargam">Sargam</option>
							<option value="both">Both</option>
						</select>
					</label>
				</div>

				<WaterfallCanvas
					events={parsed.events}
					{currentBeat}
					{transpose}
					instrumentLabel={currentInstrument.label}
					theme={currentTheme}
				/>

				<PianoKeyboard
					{labelMode}
					{sargamRootMidi}
					{activeNotes}
					onPlayNote={(m) => void handlePlayKey(m)}
				/>
			</div>
		</div>
	{/if}

	<!-- TAB 2: Instruments & Mix -->
	{#if activeTab === 'mix'}
		<div class="panel" role="tabpanel" aria-label="Instruments and mix settings">
			<h2>Choose Instrument</h2>
			<p class="muted">Click any instrument card below (or press <code>Alt+1</code>–<code>8</code>) to switch immediately.</p>
			<div class="inst-grid" role="group" aria-label="Instrument cards">
				{#each Object.entries(INSTRUMENT_CATALOG) as [id, meta], i (id)}
					<button
						type="button"
						class={['inst-card', instrumentId === id && 'selected']}
						aria-pressed={instrumentId === id}
						onclick={() => void selectInstrument(id)}
					>
						<span class="shortcut">Alt+{i + 1}</span>
						<strong>{meta.label}</strong>
						<small>{meta.credit}</small>
					</button>
				{/each}
			</div>

			<div class="mix-divider"></div>

			<h2>Sound &amp; Playback Controls</h2>
			<div class="sliders-grid">
				<label class="slider-field">
					<span>Tempo: <output>{bpm}</output> BPM</span>
					<input type="range" min="40" max="240" bind:value={bpm} />
				</label>
				<label class="slider-field">
					<span>Transpose: <output>{transpose}</output> st</span>
					<input type="range" min="-12" max="12" bind:value={transpose} />
				</label>
				<label class="slider-field">
					<span>Hall Reverb: <output>{reverbPct}</output>%</span>
					<input type="range" min="0" max="80" bind:value={reverbPct} />
				</label>
				<label class="slider-field">
					<span>Stereo Width (Pan): <output>{stereoPct}</output>%</span>
					<input type="range" min="0" max="100" bind:value={stereoPct} />
				</label>
				<label class="slider-field">
					<span>Volume: <output>{volumePct}</output>%</span>
					<input type="range" min="0" max="100" bind:value={volumePct} />
				</label>
				<label class="slider-field">
					<span>Room Acoustics</span>
					<select bind:value={roomPreset}>
						{#each ROOM_PRESETS as rp (rp.id)}
							<option value={rp.id}>{rp.label}</option>
						{/each}
					</select>
				</label>
			</div>

			<div class="checks-row">
				<label class="check-label"><input type="checkbox" bind:checked={autoAccomp} /> <span>Auto Bass Accompaniment</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={sustain} /> <span>Sustain Pedal</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={humanize} /> <span>Humanize Touch</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={metronome} /> <span>Metronome</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={loop} /> <span>Loop Playback</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={audibleScrub} /> <span>Audible Step</span></label>
				<label class="check-label"><input type="checkbox" bind:checked={srAlerts} /> <span>Screen-Reader Alerts</span></label>
			</div>
		</div>
	{/if}

	<!-- TAB 3: Timeline & Export -->
	{#if activeTab === 'timeline'}
		<div class="panel" role="tabpanel" aria-label="Note timeline and export tools">
			<div class="panel-header">
				<h2>Export, Import &amp; Share</h2>
				<div class="actions-row">
					<input
						bind:this={midiFileInput}
						type="file"
						accept=".mid,.midi,.xml,.musicxml"
						class="sr-only"
						aria-label="Import MIDI or MusicXML file"
						onchange={(e) => {
							const f = (e.currentTarget as HTMLInputElement).files?.[0];
							if (f) void handleImportFile(f);
						}}
					/>
					<button type="button" class="btn btn-secondary" onclick={() => midiFileInput?.click()}>Import MIDI / MusicXML</button>
					<button type="button" class="btn btn-secondary" onclick={exportMidi}>Export MIDI (.mid)</button>
					<button type="button" class="btn btn-secondary" onclick={() => void exportWav()}>Export WAV (.wav)</button>
					<button type="button" class="btn btn-secondary" onclick={exportTxt}>Export Notes (.txt)</button>
					<button type="button" class="btn btn-secondary" onclick={openShareDialog}>Share Link</button>
					<button type="button" class="btn btn-primary" disabled={cloudBusy} onclick={() => void saveToCloud()}>{project ? "Update Cloud Project" : "Save to Cloud"}</button>
					<button type="button" class="btn btn-secondary" onclick={saveLocal}>Save Locally</button>
					<button type="button" class="btn btn-ghost" onclick={loadLocal}>Load Saved</button>
				</div>
			</div>

			<div class="actions-row">
				<button type="button" class="btn" onclick={() => parsed.events.length && void auditionEvent(Math.max(0, stepIndex - 1))}>
					⏮ Prev Note
				</button>
				<button type="button" class="btn" onclick={() => parsed.events.length && void auditionEvent(Math.min(parsed.events.length - 1, stepIndex + 1))}>
					⏭ Next Note
				</button>
			</div>

			<NoteTimeline
				events={parsed.events}
				{audibleScrub}
				currentIndex={stepIndex}
				{transpose}
				onAudition={(i) => void auditionEvent(i)}
			/>
		</div>
	{/if}
</main>

<dialog bind:this={shareDialog} aria-labelledby="share-title">
	<div class="dialog-header">
		<h2 id="share-title">Share Your Composition</h2>
		<button type="button" class="btn btn-ghost" aria-label="Close share dialog" onclick={() => shareDialog?.close()}>✕</button>
	</div>
	<p class="muted" style="margin-bottom:0.75rem;">
		Anyone with this link can open your notes, tempo, tonic, and instrument directly in Swara Studio.
	</p>
	<label class="slider-field" style="margin-bottom:0.75rem;">
		<span>Shareable Link</span>
		<input
			id="share-url-input"
			type="text"
			readonly
			value={shareUrl}
			onfocus={(e) => (e.currentTarget as HTMLInputElement).select()}
			class="share-input"
		/>
	</label>
	<div class="actions-row">
		<button type="button" class="btn btn-primary" onclick={() => void copyShareLink()}>Copy Link</button>
		<button type="button" class="btn btn-secondary" onclick={exportMidi}>Download MIDI (.mid)</button>
		<button type="button" class="btn btn-ghost" onclick={() => shareDialog?.close()}>Close</button>
	</div>
	{#if shareStatus}
		<p class="parse-summary" role="status" style="margin-top:0.65rem;">{shareStatus}</p>
	{/if}
</dialog>

<dialog bind:this={shortcutsDialog} aria-labelledby="shortcuts-title">
	<div class="dialog-header">
		<h2 id="shortcuts-title">Keyboard Shortcuts</h2>
		<button type="button" class="btn btn-ghost" aria-label="Close shortcuts dialog" onclick={() => shortcutsDialog?.close()}>✕</button>
	</div>
	<ul class="shortcuts-list">
		<li><kbd>Space</kbd> — Play / Pause / Resume</li>
		<li><kbd>Ctrl</kbd> + <kbd>Enter</kbd> — Play / Pause from anywhere</li>
		<li><kbd>Escape</kbd> — Stop playback</li>
		<li><kbd>Alt</kbd> + <kbd>↑</kbd> / <kbd>↓</kbd> — Transpose +1 / −1 semitone</li>
		<li><kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>←</kbd> / <kbd>→</kbd> — Decrease / Increase BPM by 5</li>
		<li><kbd>Alt</kbd> + <kbd>1</kbd>–<kbd>8</kbd> — Switch instrument instantly</li>
		<li><kbd>Tab</kbd> on Piano Keys — Move chromatically (C3, C#3, D3…)</li>
	</ul>
</dialog>

<style>
	.studio-shell {
		max-width: 1400px;
		width: 100%;
		margin: 0 auto;
		padding: 1rem 1.25rem 2.5rem;
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}
	.transport-bar {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 0.75rem 1rem;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
	}
	.tb-left,
	.tb-right {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.55rem;
	}
	.playhead {
		flex: 1 0 100%;
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: .8rem;
		border-top: 1px solid var(--border);
		padding-top: .65rem;
		font-variant-numeric: tabular-nums;
	}
	.playhead .slider-field { flex: 1 1 16rem; min-width: 0; }
	.tempo { font-size: .9rem; font-weight: 650; }
	.beat-lights { display: flex; gap: .35rem; }
	.beat-lights span { border: 1px solid var(--border); border-radius: 50%; padding: .2rem .55rem; }
	.beat-lights .current { background: var(--accent); color: var(--accent-ink); font-weight: bold; }
	.feedback {
		width: 100%;
		background: var(--bg-input);
		border-inline-start: 3px solid var(--accent);
		border-radius: .25rem;
		padding: .55rem .8rem;
		font-size: .9rem;
		overflow-wrap: anywhere;
	}
	.tb-left, .tb-right, .inline-ctrl, .inline-ctrl select { min-width: 0; max-width: 100%; }
	.now-chip {
		overflow-wrap: anywhere;
		font-size: 0.88rem;
		padding: 0.35rem 0.75rem;
		border-radius: 999px;
		background: var(--bg-input);
		border: 1px solid var(--border);
	}
	.now-chip strong {
		color: var(--accent);
	}
	.muted {
		color: var(--text-muted);
		margin: 0;
	}
	.tabs-bar {
		display: flex;
		flex-wrap: wrap;
		gap: 0.45rem;
		border-bottom: 1px solid var(--border);
		padding-bottom: 0.5rem;
	}
	.tab-btn {
		min-height: 44px;
		padding: 0.45rem 1.1rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-elev);
		color: var(--text-muted);
		font: inherit;
		font-weight: 700;
		cursor: pointer;
	}
	.tab-btn.active {
		background: var(--accent);
		color: var(--accent-ink);
		border-color: var(--accent);
	}
	.compose-grid {
		display: grid;
		grid-template-columns: minmax(320px, 460px) 1fr;
		gap: 1rem;
	}
	@media (max-width: 980px) {
		.compose-grid {
			grid-template-columns: 1fr;
		}
	}
	.panel {
		background: var(--bg-elev);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 1.1rem;
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
		min-width: 0;
	}
	.panel-header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem;
	}
	.panel h2 {
		margin: 0;
		font-size: 1.08rem;
	}
	.inline-ctrl {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.35rem;
		font-size: 0.82rem;
		color: var(--text-muted);
	}
	.preset-pills,
	.actions-row,
	.checks-row {
		display: flex;
		flex-wrap: wrap;
		gap: 0.45rem;
		align-items: center;
	}
	.status-row {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 0.5rem;
	}
	.parse-summary {
		margin: 0;
		font-size: 0.82rem;
		color: var(--secondary);
		font-weight: 600;
	}
	.paste-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
	}
	.paste-row .parse-summary {
		flex: 1 1 14rem;
		font-weight: 400;
		color: var(--text-muted);
	}
	.badge {
		font-size: 0.75rem;
		font-weight: 700;
		padding: 0.2rem 0.55rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--bg-input);
		color: var(--text-muted);
	}
	.badge.ready {
		color: var(--secondary);
		border-color: var(--secondary);
	}
	.badge.loading {
		color: var(--accent);
		border-color: var(--accent);
	}
	.inst-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: 0.75rem;
	}
	.inst-card {
		text-align: left;
		background: var(--bg-input);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 12px;
		padding: 0.9rem 1rem;
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		cursor: pointer;
		font: inherit;
	}
	.inst-card:hover {
		border-color: var(--accent);
	}
	.inst-card.selected {
		border-color: var(--accent);
		box-shadow: 0 0 0 2px rgba(242, 183, 73, 0.25);
	}
	.inst-card .shortcut {
		font-size: 0.72rem;
		color: var(--secondary);
		font-weight: 700;
	}
	.inst-card small {
		color: var(--text-muted);
		font-size: 0.78rem;
	}
	.mix-divider {
		border-top: 1px solid var(--border);
		margin: 0.25rem 0;
	}
	.sliders-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: 0.75rem 1.25rem;
	}
	.slider-field {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		font-size: 0.84rem;
	}
	.slider-field input[type='range'] {
		width: 100%;
		min-height: 34px;
		accent-color: var(--accent);
		cursor: pointer;
	}
	.check-label {
		display: inline-flex;
		align-items: center;
		gap: 0.4rem;
		min-height: 44px;
		font-size: 0.86rem;
		cursor: pointer;
	}
	.check-label input[type='checkbox'] {
		width: 20px;
		height: 20px;
		accent-color: var(--accent);
	}
	.process-box {
		border-top: 1px solid var(--border);
		padding-top: 0.75rem;
		display: flex;
		flex-direction: column;
		gap: 0.55rem;
	}
	.process-msg {
		margin: 0;
		font-size: 0.84rem;
		color: var(--secondary);
		font-weight: 600;
	}
	.share-input {
		width: 100%;
		background: var(--bg-input);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 0.55rem 0.7rem;
		min-height: 44px;
		font-family: ui-monospace, monospace;
		font-size: 0.82rem;
	}
	dialog {
		background: var(--bg-elev);
		color: var(--text);
		border: 2px solid var(--border);
		border-radius: 12px;
		max-width: 500px;
		width: calc(100% - 2rem);
		padding: 1rem 1.2rem;
	}
	dialog::backdrop {
		background: rgba(0, 0, 0, 0.68);
	}
	.dialog-header {
		display: flex;
		justify-content: space-between;
		align-items: center;
		margin-bottom: 0.5rem;
	}
	.dialog-header h2 {
		margin: 0;
		font-size: 1.1rem;
	}
	.shortcuts-list {
		margin: 0;
		padding-left: 1.2rem;
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
		font-size: 0.9rem;
	}
	kbd {
		background: var(--bg-input);
		border: 1px solid var(--border);
		border-radius: 4px;
		padding: 0.1rem 0.4rem;
		font-family: ui-monospace, monospace;
		font-size: 0.85em;
	}
</style>
