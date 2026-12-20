import { base } from '$app/paths';

export interface InstrumentMeta {
	label: string;
	kind: 'splendid' | 'ep' | 'soundfont' | 'recordings' | 'drums';
	sfName?: string;
	credit: string;
}

export const INSTRUMENT_CATALOG: Record<string, InstrumentMeta> = {
	'splendid-grand': {
		label: 'Concert Grand Piano',
		kind: 'splendid',
		credit: 'Local Salamander Yamaha C5 recordings by Alexander Holm (CC BY 3.0); hosted Splendid Grand recordings as backup.'
	},
	'electric-piano': {
		label: 'Electric Piano (CP80)',
		kind: 'ep',
		credit: 'Warm vintage stage electric piano recordings.'
	},
	'rhodes-ep': {
		label: 'Rhodes Electric Piano',
		kind: 'soundfont',
		sfName: 'electric_piano_1',
		credit: 'Warm classic Rhodes-style electric piano (MusyngKite open soundfont).'
	},
	'acoustic-grand': {
		label: 'Bright Acoustic Piano',
		kind: 'soundfont',
		sfName: 'bright_acoustic_piano',
		credit: 'Clear upright/bright acoustic piano tones.'
	},
	'guitar-nylon': {
		label: 'Acoustic Guitar (Nylon)',
		kind: 'soundfont',
		sfName: 'acoustic_guitar_nylon',
		credit: 'Warm classical nylon-string guitar recordings.'
	},
	'guitar-steel': {
		label: 'Acoustic Guitar (Steel)',
		kind: 'soundfont',
		sfName: 'acoustic_guitar_steel',
		credit: 'Crisp steel-string acoustic guitar recordings.'
	},
	'concert-flute': {
		label: 'Concert Flute',
		kind: 'soundfont',
		sfName: 'flute',
		credit: 'Expressive orchestral concert flute recordings.'
	},
	'pan-flute': {
		label: 'Pan Flute (bansuri-style)',
		kind: 'soundfont',
		sfName: 'pan_flute',
		credit: 'Breathy, soothing wooden flute tones.'
	},
	strings: {
		label: 'Orchestral Strings',
		kind: 'soundfont',
		sfName: 'string_ensemble_1',
		credit: 'Lush ensemble strings for atmospheric chords.'
	},
	sitar: {
		label: 'Indian Sitar (Raikar recordings)', kind: 'recordings',
		credit: 'Dr. Narayan Bhagawan Raikar, CC0. Requires the server sample bank.'
	},
	'drum-kit': {
		label: 'Studio Drum Kit (Percussion)',
		kind: 'drums',
		credit: 'Built-in multi-voice Kick, Snare, Hi-Hat, Tom, Clap & Crash percussion engine (GM MIDI 35–51).'
	},
};

type SampledInstrument = {
	load: Promise<unknown>;
	stopAll?: () => void;
	start: (args: { note: number; time?: number; duration?: number; velocity?: number }) => void;
	stop?: () => void;
	output?: { connect?: (node: AudioNode) => void };
};

async function cachedFetch(url: URL, cacheName: string, timeoutMs: number): Promise<Response> {
	if (typeof caches !== 'undefined') {
		try {
			const cache = await caches.open(cacheName);
			const hit = await cache.match(url.toString());
			if (hit) return hit;
		} catch {
			// fall back to network fetch
		}
	}
	return fetch(url, { signal: AbortSignal.timeout(timeoutMs) });
}

// Locally hosted or browser-cached licensed recordings used with both live and offline audio.
type Recording = { note: number; file: string; velocity?: number };
async function createRecordingInstrument(ctx: BaseAudioContext, destination: AudioNode, id: string): Promise<SampledInstrument> {
	const url = new URL(`${base}/samples/${id}/manifest.json`, location.href);
	const res = await cachedFetch(url, 'swara-samples-v1', 10000);
	if (!res.ok) throw new Error('Recording bank unavailable');
	const bank = await res.json() as { samples: Recording[] };
	if (!Array.isArray(bank.samples) || !bank.samples.length || bank.samples.length > 500) throw new Error('Invalid recording bank');
	const load = async (sample: Recording) => {
		if (!Number.isInteger(sample.note) || sample.note < 0 || sample.note > 127 || !/^[a-zA-Z0-9_.-]+$/.test(sample.file)) throw new Error('Invalid sample');
		const response = await cachedFetch(new URL(sample.file, url), 'swara-samples-v1', 30000);
		if (!response.ok) throw new Error('Recording missing');
		return { ...sample, buffer: await ctx.decodeAudioData(await response.arrayBuffer()) };
	};
	const entries: Awaited<ReturnType<typeof load>>[] = [];
	for (let i = 0; i < bank.samples.length; i += 8) entries.push(...await Promise.all(bank.samples.slice(i, i + 8).map(load)));
	const voices = new Set<AudioBufferSourceNode>();
	return {
		load: Promise.resolve(),
		start({ note, time = ctx.currentTime, duration = 1, velocity = 90 }) {
			const nearest = entries.reduce((a, b) => (Math.abs(b.note - note) * 128 + Math.abs((b.velocity ?? 90) - velocity) < Math.abs(a.note - note) * 128 + Math.abs((a.velocity ?? 90) - velocity)) ? b : a);
			const source = ctx.createBufferSource();
			source.buffer = nearest.buffer;
			source.playbackRate.value = Math.pow(2, (note - nearest.note) / 12);
			const gain = ctx.createGain();
			const peak = Math.min(0.88, Math.pow(Math.max(1, velocity) / 127, 0.85) * 0.85);
			// 3ms anti-click micro-attack + natural exponential release tail
			gain.gain.setValueAtTime(0.0001, time);
			gain.gain.linearRampToValueAtTime(peak, time + 0.003);
			gain.gain.setTargetAtTime(0.0001, time + duration, 0.095);
			const pan = ctx.createStereoPanner();
			pan.pan.value = midiToStereoPan(note, 0.42);
			source.connect(gain); gain.connect(pan); pan.connect(destination);
			voices.add(source);
			source.onended = () => { voices.delete(source); source.disconnect(); gain.disconnect(); pan.disconnect(); };
			source.start(time); source.stop(time + duration + 0.65);
		},
		stopAll() { for (const voice of voices) { try { voice.stop(); } catch {} } voices.clear(); }
	};
}

function createDrumKitInstrument(ctx: BaseAudioContext, destination: AudioNode): SampledInstrument {
	const noiseLength = Math.floor(ctx.sampleRate * 0.5);
	const noiseBuffer = ctx.createBuffer(1, noiseLength, ctx.sampleRate);
	const data = noiseBuffer.getChannelData(0);
	for (let i = 0; i < noiseLength; i++) data[i] = Math.random() * 2 - 1;
	const active = new Set<AudioScheduledSourceNode>();
	const track = (node: AudioScheduledSourceNode) => {
		active.add(node);
		node.onended = () => active.delete(node);
	};
	return {
		load: Promise.resolve(),
		start({ note, time = ctx.currentTime, velocity = 100 }) {
			const vel = Math.max(0.15, Math.min(1, velocity / 127));
			const n = note % 128;
			if (n === 35 || n === 36 || n === 60) {
				// Kick drum
				const osc = ctx.createOscillator();
				const gain = ctx.createGain();
				osc.type = 'sine';
				osc.frequency.setValueAtTime(145, time);
				osc.frequency.exponentialRampToValueAtTime(42, time + 0.14);
				gain.gain.setValueAtTime(0.95 * vel, time);
				gain.gain.exponentialRampToValueAtTime(0.001, time + 0.32);
				osc.connect(gain); gain.connect(destination);
				track(osc); osc.start(time); osc.stop(time + 0.34);
			} else if (n === 38 || n === 40 || n === 39 || n === 62) {
				// Snare / Clap
				const src = ctx.createBufferSource();
				src.buffer = noiseBuffer;
				const filter = ctx.createBiquadFilter();
				filter.type = 'bandpass';
				filter.frequency.value = n === 39 ? 1600 : 1200;
				filter.Q.value = 0.8;
				const gain = ctx.createGain();
				gain.gain.setValueAtTime(0.65 * vel, time);
				gain.gain.exponentialRampToValueAtTime(0.001, time + (n === 39 ? 0.18 : 0.22));
				src.connect(filter); filter.connect(gain); gain.connect(destination);
				track(src); src.start(time); src.stop(time + 0.24);
				const body = ctx.createOscillator();
				const bg = ctx.createGain();
				body.type = 'triangle';
				body.frequency.setValueAtTime(185, time);
				body.frequency.exponentialRampToValueAtTime(95, time + 0.09);
				bg.gain.setValueAtTime(0.42 * vel, time);
				bg.gain.exponentialRampToValueAtTime(0.001, time + 0.12);
				body.connect(bg); bg.connect(destination);
				track(body); body.start(time); body.stop(time + 0.14);
			} else if (n === 42 || n === 44 || n === 46 || n === 49 || n === 51) {
				// Hi-Hat (closed/open) & Crash/Ride
				const src = ctx.createBufferSource();
				src.buffer = noiseBuffer;
				const hp = ctx.createBiquadFilter();
				hp.type = 'highpass';
				hp.frequency.value = n === 49 ? 5200 : 7500;
				const dur = n === 49 ? 0.5 : n === 46 || n === 51 ? 0.28 : 0.075;
				const gain = ctx.createGain();
				gain.gain.setValueAtTime((n === 49 ? 0.42 : 0.32) * vel, time);
				gain.gain.exponentialRampToValueAtTime(0.001, time + dur);
				src.connect(hp); hp.connect(gain); gain.connect(destination);
				track(src); src.start(time); src.stop(time + dur + 0.02);
			} else {
				// Toms mapped across remaining pitches
				const baseFreq = 90 + ((n % 12) * 14);
				const osc = ctx.createOscillator();
				const gain = ctx.createGain();
				osc.type = 'sine';
				osc.frequency.setValueAtTime(baseFreq * 1.45, time);
				osc.frequency.exponentialRampToValueAtTime(baseFreq * 0.65, time + 0.2);
				gain.gain.setValueAtTime(0.7 * vel, time);
				gain.gain.exponentialRampToValueAtTime(0.001, time + 0.26);
				osc.connect(gain); gain.connect(destination);
				track(osc); osc.start(time); osc.stop(time + 0.28);
			}
		},
		stopAll() { for (const s of active) { try { s.stop(); } catch {} } active.clear(); }
	};
}

async function loadSampledInstrument(ctx: BaseAudioContext, destination: AudioNode, id: string): Promise<SampledInstrument> {
	const meta = INSTRUMENT_CATALOG[id] ?? INSTRUMENT_CATALOG['splendid-grand'];
	if (meta.kind === 'drums') return createDrumKitInstrument(ctx, destination);
	if (meta.kind === 'recordings') return createRecordingInstrument(ctx, destination, id);
	const smplr = await import('smplr');
	const context = ctx as AudioContext;
	let inst: SampledInstrument;
	if (meta.kind === 'splendid') {
		// Prefer the local recording bank if installed, then the hosted multi-velocity Steinway collection.
		try { return await createRecordingInstrument(ctx, destination, id); } catch { /* hosted source below */ }
		inst = new smplr.SplendidGrandPiano(context, { destination }) as unknown as SampledInstrument;
	} else if (meta.kind === 'ep') {
		inst = new smplr.ElectricPiano(context, { instrument: 'CP80', destination }) as unknown as SampledInstrument;
	} else {
		inst = new smplr.Soundfont(context, { instrument: meta.sfName!, kit: 'MusyngKite', destination }) as unknown as SampledInstrument;
	}
	await new Promise<void>((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error("Recording host timed out")), 45000);
		Promise.resolve(inst.load).then(() => { clearTimeout(timer); resolve(); }, (err) => { clearTimeout(timer); reject(err); });
	});
	return inst;
}

export type RoomPreset = 'dry' | 'room' | 'hall' | 'cathedral';

const ROOM_PARAMS: Record<RoomPreset, { label: string; duration: number; decay: number; damp: number }> = {
	dry: { label: 'Dry Studio', duration: 0.35, decay: 6.0, damp: 0.65 },
	room: { label: 'Small Room', duration: 1.1, decay: 3.8, damp: 0.48 },
	hall: { label: 'Concert Hall', duration: 2.6, decay: 2.75, damp: 0.32 },
	cathedral: { label: 'Cathedral', duration: 4.2, decay: 2.1, damp: 0.22 }
};

export const ROOM_PRESETS: { id: RoomPreset; label: string }[] = [
	{ id: 'dry', label: 'Dry Studio' },
	{ id: 'room', label: 'Small Room' },
	{ id: 'hall', label: 'Concert Hall' },
	{ id: 'cathedral', label: 'Cathedral' }
];

/**
 * Generates a smooth, stereo-decorrelated acoustic impulse response
 * with gentle high-frequency damping so reverb tails sound natural and never metallic.
 */
function createHallImpulse(ctx: AudioContext, duration = 2.6, decay = 2.75, dampBase = 0.28): AudioBuffer {
	const rate = ctx.sampleRate;
	const length = Math.floor(rate * duration);
	const impulse = ctx.createBuffer(2, length, rate);
	for (let ch = 0; ch < 2; ch++) {
		const data = impulse.getChannelData(ch);
		let prev = 0;
		for (let i = 0; i < length; i++) {
			const t = i / length;
			const pre = i < rate * 0.018 ? i / (rate * 0.018) : 1;
			const env = pre * Math.pow(1 - t, decay);
			const white = Math.random() * 2 - 1;
			const damp = dampBase + 0.54 * t;
			prev = prev + (1 - Math.min(0.95, damp)) * (white - prev);
			data[i] = prev * env;
		}
	}
	return impulse;
}

/**
 * Acoustic stereo panning: bass notes sit gently left, treble notes gently right.
 */
export function midiToStereoPan(midi: number, width = 0.65): number {
	const normalized = Math.max(-1, Math.min(1, (midi - 60) / 36));
	return normalized * Math.max(0, Math.min(1, width));
}

/**
 * Natural logarithmic velocity response so soft playing sounds genuinely intimate.
 */
function expressVelocity(v: number): number {
	const clamped = Math.max(0.08, Math.min(1, v));
	return Math.round(Math.max(18, Math.min(124, Math.pow(clamped, 1.3) * 122)));
}

export class StudioAudioEngine {
	ctx: AudioContext | null = null;
	private masterGain: GainNode | null = null;
	private limiter: DynamicsCompressorNode | null = null;
	private compressor: DynamicsCompressorNode | null = null;
	private lowShelf: BiquadFilterNode | null = null;
	private bodyResonance: BiquadFilterNode | null = null;
	private highShelf: BiquadFilterNode | null = null;
	private dryGain: GainNode | null = null;
	private wetGain: GainNode | null = null;
	private reverb: ConvolverNode | null = null;
	private loaded = new Map<string, SampledInstrument>();
	private pending = new Map<string, Promise<SampledInstrument>>();
	private sampleBus: GainNode | null = null;
	private failed = new Set<string>();
	private loadToken = 0;

	currentId = 'splendid-grand';
	roomPreset: RoomPreset = 'room';
	sustain = true;
	volume = 0.85;
	reverbMix = 0.16;
	stereoWidth = 0.65;
	onStatus: (kind: 'ready' | 'loading' | 'fallback', message: string) => void = () => {};

	setRoom(preset: RoomPreset): void {
		this.roomPreset = preset in ROOM_PARAMS ? preset : 'hall';
		if (!this.ctx || !this.reverb) return;
		const p = ROOM_PARAMS[this.roomPreset];
		this.reverb.buffer = createHallImpulse(this.ctx, p.duration, p.decay, p.damp);
	}

	ensureContext(): AudioContext {
		if (!this.ctx) {
			const AudioCtx =
				window.AudioContext ||
				(window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
			this.ctx = new AudioCtx();
			this.sampleBus = this.ctx.createGain();

			// Studio signal chain: dry/wet -> low warmth -> body resonance -> air shelf -> compressor -> master
			this.dryGain = this.ctx.createGain();
			this.wetGain = this.ctx.createGain();
			this.reverb = this.ctx.createConvolver();
			const rp = ROOM_PARAMS[this.roomPreset];
			this.reverb.buffer = createHallImpulse(this.ctx, rp.duration, rp.decay, rp.damp);

			this.lowShelf = this.ctx.createBiquadFilter();
			this.lowShelf.type = 'lowshelf';
			this.lowShelf.frequency.value = 170;
			this.lowShelf.gain.value = 1.6;

			this.bodyResonance = this.ctx.createBiquadFilter();
			this.bodyResonance.type = 'peaking';
			this.bodyResonance.frequency.value = 260;
			this.bodyResonance.Q.value = 0.9;
			this.bodyResonance.gain.value = 1.4;

			this.highShelf = this.ctx.createBiquadFilter();
			this.highShelf.type = 'highshelf';
			this.highShelf.frequency.value = 5000;
			this.highShelf.gain.value = 1.1;

			this.compressor = this.ctx.createDynamicsCompressor();
			this.compressor.threshold.value = -9;
			this.compressor.knee.value = 20;
			this.compressor.ratio.value = 1.7;
			this.compressor.attack.value = 0.01;
			this.compressor.release.value = 0.22;

			// Peak protection compressor so dense chords never clip digitally
			this.limiter = this.ctx.createDynamicsCompressor();
			this.limiter.threshold.value = -1.0;
			this.limiter.knee.value = 0;
			this.limiter.ratio.value = 20;
			this.limiter.attack.value = 0.002;
			this.limiter.release.value = 0.08;

			this.masterGain = this.ctx.createGain();

			this.sampleBus.connect(this.dryGain);
			this.sampleBus.connect(this.wetGain);
			this.dryGain.connect(this.lowShelf);
			this.wetGain.connect(this.reverb);
			this.reverb.connect(this.lowShelf);
			this.lowShelf.connect(this.bodyResonance);
			this.bodyResonance.connect(this.highShelf);
			this.highShelf.connect(this.compressor);
			this.compressor.connect(this.limiter);
			this.limiter.connect(this.masterGain);
			this.masterGain.connect(this.ctx.destination);

			this.setVolume(this.volume);
			this.setReverb(this.reverbMix);
			this.applyInstrumentVoicing(this.currentId);
		}
		if (this.ctx.state === 'suspended') {
			void this.ctx.resume();
		}
		return this.ctx;
	}

	private applyInstrumentVoicing(id: string): void {
		if (!this.lowShelf || !this.bodyResonance || !this.highShelf || !this.ctx) return;
		const now = this.ctx.currentTime;
		if (id.includes('flute')) {
			this.lowShelf.gain.setTargetAtTime(-1.2, now, 0.04);
			this.bodyResonance.gain.setTargetAtTime(0.8, now, 0.04);
			this.highShelf.gain.setTargetAtTime(2.6, now, 0.04);
		} else if (id.includes('guitar')) {
			this.lowShelf.gain.setTargetAtTime(0.8, now, 0.04);
			this.bodyResonance.gain.setTargetAtTime(2.0, now, 0.04);
			this.highShelf.gain.setTargetAtTime(2.2, now, 0.04);
		} else if (id === 'strings') {
			this.lowShelf.gain.setTargetAtTime(2.2, now, 0.04);
			this.bodyResonance.gain.setTargetAtTime(1.6, now, 0.04);
			this.highShelf.gain.setTargetAtTime(0.6, now, 0.04);
		} else {
			this.lowShelf.gain.setTargetAtTime(1.6, now, 0.04);
			this.bodyResonance.gain.setTargetAtTime(1.4, now, 0.04);
			this.highShelf.gain.setTargetAtTime(1.3, now, 0.04);
		}
	}

	setVolume(val: number): void {
		this.volume = Math.max(0, Math.min(1, val));
		if (this.masterGain && this.ctx) {
			this.masterGain.gain.setTargetAtTime(this.volume * 0.88, this.ctx.currentTime, 0.02);
		}
	}

	setReverb(val: number): void {
		this.reverbMix = Math.max(0, Math.min(0.85, val));
		if (this.wetGain && this.dryGain && this.ctx) {
			this.wetGain.gain.setTargetAtTime(this.reverbMix * 0.9, this.ctx.currentTime, 0.03);
			this.dryGain.gain.setTargetAtTime(1 - this.reverbMix * 0.25, this.ctx.currentTime, 0.03);
		}
	}

	hasLoaded(id: string): boolean {
		return this.loaded.has(id);
	}

	hasFailed(id: string): boolean {
		return this.failed.has(id);
	}

	async selectInstrument(id: string, forceRetry = false): Promise<void> {
		const targetId = Object.prototype.hasOwnProperty.call(INSTRUMENT_CATALOG, id) ? id : 'splendid-grand';
		this.currentId = targetId;
		const token = ++this.loadToken;
		const meta = INSTRUMENT_CATALOG[targetId];
		const ctx = this.ensureContext();
		this.applyInstrumentVoicing(targetId);
		if (forceRetry) this.failed.delete(targetId);
		if (this.loaded.has(targetId)) {
			this.onStatus('ready', `${meta.label} recordings ready`);
			return;
		}
		this.onStatus('loading', `Loading real recordings for ${meta.label}...`);
		try {
			let promise = this.pending.get(targetId);
			if (!promise) {
				promise = loadSampledInstrument(ctx, this.sampleBus!, targetId);
				this.pending.set(targetId, promise);
			}
			const inst = await promise;
			this.loaded.set(targetId, inst);
			this.failed.delete(targetId);
			if (token === this.loadToken) this.onStatus('ready', `${meta.label} recordings ready`);
		} catch (err) {
			console.warn('Sample loading failed:', err);
			this.failed.add(targetId);
			if (token === this.loadToken) this.onStatus('fallback', `Could not load ${meta.label} recordings. Retry when connected.`);
		} finally { this.pending.delete(targetId); }
	}

	playNote(midi: number, opts: { time?: number; duration?: number; velocity?: number } = {}): void {
		const ctx = this.ensureContext();
		const when = Math.max(ctx.currentTime, opts.time ?? ctx.currentTime);
		const baseDur = opts.duration ?? 0.8;
		const dur = this.sustain ? baseDur * 1.1 + 0.12 : baseDur;
		const inst = this.loaded.get(this.currentId);
		if (!inst) return;
		inst.start({ note: midi, time: when, duration: dur, velocity: expressVelocity(opts.velocity ?? 0.8) });
	}

	stopAll(): void {
		for (const inst of this.loaded.values()) {
			try { if (inst.stopAll) inst.stopAll(); else inst.stop?.(); } catch {}
		}
	}

}

/**
 * Render parsed events offline to a stereo 16-bit PCM WAV file using OfflineAudioContext.
 */
export async function renderEventsToWav(
	events: { midi: number[]; startBeat: number; durationBeats: number; velocity: number }[],
	bpm: number,
	transpose: number,
	opts: { reverbMix?: number; stereoWidth?: number; sustain?: boolean; instrumentId?: string; room?: RoomPreset; onProgress?: (message: string) => void } = {}
): Promise<Blob> {
	const sampleRate = 44100;
	const secPerBeat = 60 / Math.max(40, Math.min(240, bpm));
	const totalBeats = events.reduce((m, e) => Math.max(m, e.startBeat + e.durationBeats), 1);
	const totalSec = totalBeats * secPerBeat + 6;
	if (totalSec > 600) throw new Error('WAV export supports scores of up to 10 minutes.');
	const offline = new OfflineAudioContext(2, Math.ceil(totalSec * sampleRate), sampleRate);
	const bus = offline.createGain();
	const dry = offline.createGain();
	const wet = offline.createGain();
	const reverb = offline.createConvolver();
	const room = ROOM_PARAMS[opts.room ?? 'room'];
	reverb.buffer = createHallImpulse(offline as unknown as AudioContext, room.duration, room.decay, room.damp);
	wet.gain.value = opts.reverbMix ?? 0.16;
	dry.gain.value = 0.85;
	bus.connect(dry); bus.connect(wet); wet.connect(reverb);
	const limiter = offline.createDynamicsCompressor();
	limiter.threshold.value = -2; limiter.ratio.value = 12;
	dry.connect(limiter); reverb.connect(limiter); limiter.connect(offline.destination);
	opts.onProgress?.('Loading recorded instrument for WAV export...');
	const instrument = await loadSampledInstrument(offline, bus, opts.instrumentId ?? 'splendid-grand');
	for (const ev of events) {
		const time = Math.max(0, ev.startBeat * secPerBeat);
		const duration = ev.durationBeats * secPerBeat * (opts.sustain === false ? 1 : 1.1);
		ev.midi.forEach((m, i) => instrument.start({ note: Math.max(21, Math.min(108, m + transpose)), time: time + i * 0.008, duration, velocity: expressVelocity(ev.velocity) }));
	}
	opts.onProgress?.('Rendering recorded notes to stereo WAV...');
	return audioBufferToWavBlob(await offline.startRendering());
}

function audioBufferToWavBlob(buffer: AudioBuffer): Blob {
	const numChannels = buffer.numberOfChannels;
	const length = buffer.length * numChannels * 2;
	const arrayBuf = new ArrayBuffer(44 + length);
	const view = new DataView(arrayBuf);
	const writeStr = (off: number, s: string) => {
		for (let i = 0; i < s.length; i++) view.setUint8(off + i, s.charCodeAt(i));
	};
	writeStr(0, 'RIFF');
	view.setUint32(4, 36 + length, true);
	writeStr(8, 'WAVE');
	writeStr(12, 'fmt ');
	view.setUint32(16, 16, true);
	view.setUint16(20, 1, true);
	view.setUint16(22, numChannels, true);
	view.setUint32(24, buffer.sampleRate, true);
	view.setUint32(28, buffer.sampleRate * numChannels * 2, true);
	view.setUint16(32, numChannels * 2, true);
	view.setUint16(34, 16, true);
	writeStr(36, 'data');
	view.setUint32(40, length, true);

	const channels = Array.from({ length: numChannels }, (_, i) => buffer.getChannelData(i));
	let pos = 44;
	for (let i = 0; i < buffer.length; i++) {
		for (let ch = 0; ch < numChannels; ch++) {
			const sample = Math.max(-1, Math.min(1, channels[ch][i]));
			view.setInt16(pos, sample < 0 ? sample * 0x8000 : sample * 0x7fff, true);
			pos += 2;
		}
	}
	return new Blob([arrayBuf], { type: 'audio/wav' });
}
