import { base } from '$app/paths';

export const SAMPLE_CACHE_NAME = 'swara-samples-v1';

export interface SamplePackInfo {
	id: string;
	name: string;
	subtitle: string;
	license: string;
	quality: string;
	estimatedSize: string;
	sourceUrl: string;
	description: string;
	externalCdn?: boolean;
	cdnManifestUrl?: string;
}

export const SAMPLE_PACK_CATALOG: Record<string, SamplePackInfo> = {
	'splendid-grand': {
		id: 'splendid-grand',
		name: 'Salamander Grand Piano V3 (Yamaha C5)',
		subtitle: 'Multi-velocity acoustic concert grand',
		license: 'CC BY 3.0 — Alexander Holm',
		quality: '3 velocity layers • Stereo HQ',
		estimatedSize: '~15 MB',
		sourceUrl: 'https://archive.org/details/SalamanderGrandPianoV3',
		description:
			'Open-source Yamaha C5 grand piano recordings captured across soft, medium, and strong key velocities for natural, expressive dynamics.'
	},
	sitar: {
		id: 'sitar',
		name: 'Indian Concert Sitar (Raikar)',
		subtitle: 'Authentic plucked attack recordings',
		license: 'CC0 Public Domain — Dr. Narayan Bhagawan Raikar',
		quality: 'Acoustic recordings • MP3 HQ',
		estimatedSize: '~2.3 MB',
		sourceUrl: 'https://github.com/sfzinstruments/Discord-SFZ-GM-Bank',
		description:
			'Open-licensed classical sitar recordings mapped from the Discord SFZ GM Bank for expressive Indian melodies and alaap passages.'
	},
	'bright-piano': {
		id: 'bright-piano',
		name: 'Bright Acoustic Piano (MusyngKite)',
		subtitle: 'Crisp upright & studio pop piano (Open CDN)',
		license: 'Open SoundFont (via gleitz/midi-js-soundfonts CDN)',
		quality: 'Browser-cached • Zero server hosting',
		estimatedSize: '~1.2 MB',
		sourceUrl: 'https://github.com/gleitz/midi-js-soundfonts',
		description:
			'Downloaded straight from the open-source midi-js-soundfonts CDN into your browser cache. Ideal for upbeat pop and background cues.',
		externalCdn: true,
		cdnManifestUrl: 'https://gleitz.github.io/midi-js-soundfonts/MusyngKite/bright_acoustic_piano-mp3.js'
	},
	'electric-piano-rhodes': {
		id: 'electric-piano-rhodes',
		name: 'Rhodes / Electric Piano 1 (MusyngKite)',
		subtitle: 'Warm vintage electric piano (Open CDN)',
		license: 'Open SoundFont (via gleitz/midi-js-soundfonts CDN)',
		quality: 'Browser-cached • Zero server hosting',
		estimatedSize: '~1.4 MB',
		sourceUrl: 'https://github.com/gleitz/midi-js-soundfonts',
		description:
			'Warm Rhodes-style electric piano tones fetched directly from open CDN into your browser storage for lo-fi, R&B, and chill backing tracks.',
		externalCdn: true,
		cdnManifestUrl: 'https://gleitz.github.io/midi-js-soundfonts/MusyngKite/electric_piano_1-mp3.js'
	},
	'acoustic-guitar-nylon': {
		id: 'acoustic-guitar-nylon',
		name: 'Classical Nylon Guitar (MusyngKite)',
		subtitle: 'Warm plucked acoustic strings (Open CDN)',
		license: 'Open SoundFont (via gleitz/midi-js-soundfonts CDN)',
		quality: 'Browser-cached • Zero server hosting',
		estimatedSize: '~1.3 MB',
		sourceUrl: 'https://github.com/gleitz/midi-js-soundfonts',
		description:
			'Fingerstyle acoustic guitar samples cached right in your browser for gentle intros, arpeggios, and devotional melodies.',
		externalCdn: true,
		cdnManifestUrl: 'https://gleitz.github.io/midi-js-soundfonts/MusyngKite/acoustic_guitar_nylon-mp3.js'
	},
	'string-ensemble': {
		id: 'string-ensemble',
		name: 'Orchestral String Ensemble (MusyngKite)',
		subtitle: 'Lush cinematic pads & chords (Open CDN)',
		license: 'Open SoundFont (via gleitz/midi-js-soundfonts CDN)',
		quality: 'Browser-cached • Zero server hosting',
		estimatedSize: '~1.5 MB',
		sourceUrl: 'https://github.com/gleitz/midi-js-soundfonts',
		description:
			'Full string section soundfont fetched directly from open CDN into your browser for rich background music beds and film scores.',
		externalCdn: true,
		cdnManifestUrl: 'https://gleitz.github.io/midi-js-soundfonts/MusyngKite/string_ensemble_1-mp3.js'
	}
};

export interface PackCacheStatus {
	id: string;
	available: boolean;
	manifestUrl: string;
	cached: boolean;
	cachedFiles: number;
	totalFiles: number;
}

export async function fetchAvailableBanks(): Promise<{ id: string; available: boolean; manifest: string }[]> {
	const res = await fetch(`${base}/api/sample-banks`, { cache: 'no-store' });
	if (!res.ok) throw new Error('Unable to reach sample catalog');
	const data = (await res.json()) as { banks: { id: string; available: boolean; manifest: string }[] };
	return data.banks ?? [];
}

export async function getPackCacheStatus(id: string, manifestUrl: string): Promise<PackCacheStatus> {
	if (typeof caches === 'undefined') {
		return { id, available: true, manifestUrl, cached: false, cachedFiles: 0, totalFiles: 0 };
	}
	try {
		const cache = await caches.open(SAMPLE_CACHE_NAME);
		const manifestRes = await cache.match(manifestUrl);
		if (!manifestRes) {
			return { id, available: true, manifestUrl, cached: false, cachedFiles: 0, totalFiles: 0 };
		}
		const bank = (await manifestRes.json()) as { samples: { file: string }[] };
		const samples = bank.samples ?? [];
		let cachedFiles = 0;
		for (const s of samples) {
			const fileUrl = new URL(s.file, new URL(manifestUrl, location.href)).toString();
			const hit = await cache.match(fileUrl);
			if (hit) cachedFiles++;
		}
		return {
			id,
			available: true,
			manifestUrl,
			cached: samples.length > 0 && cachedFiles === samples.length,
			cachedFiles,
			totalFiles: samples.length
		};
	} catch {
		return { id, available: true, manifestUrl, cached: false, cachedFiles: 0, totalFiles: 0 };
	}
}

export async function downloadPackToBrowser(
	id: string,
	manifestUrl: string,
	onProgress?: (done: number, total: number, currentFile: string) => void
): Promise<{ totalFiles: number }> {
	if (typeof caches === 'undefined') {
		throw new Error('Your browser does not support Cache Storage.');
	}
	const cache = await caches.open(SAMPLE_CACHE_NAME);
	const absManifest = new URL(manifestUrl, location.href).toString();
	const res = await fetch(absManifest, { cache: 'no-store' });
	if (!res.ok) throw new Error(`Sample bank "${id}" is not available on the server.`);
	const clone = res.clone();
	const bank = (await res.json()) as { samples: { file: string }[] };
	const samples = bank.samples ?? [];
	if (!samples.length) throw new Error('Sample manifest is empty.');

	await cache.put(absManifest, clone);
	let done = 0;
	for (const s of samples) {
		const fileUrl = new URL(s.file, absManifest).toString();
		onProgress?.(done, samples.length, s.file);
		const fileRes = await fetch(fileUrl);
		if (!fileRes.ok) throw new Error(`Failed downloading ${s.file}`);
		await cache.put(fileUrl, fileRes);
		done++;
		onProgress?.(done, samples.length, s.file);
	}
	return { totalFiles: samples.length };
}

export async function removePackFromCache(id: string, manifestUrl: string): Promise<number> {
	if (typeof caches === 'undefined') return 0;
	const cache = await caches.open(SAMPLE_CACHE_NAME);
	const absManifest = new URL(manifestUrl, location.href).toString();
	let removed = 0;
	const keys = await cache.keys();
	const prefix = `/samples/${id}/`;
	for (const req of keys) {
		if (req.url === absManifest || new URL(req.url).pathname.includes(prefix)) {
			if (await cache.delete(req)) removed++;
		}
	}
	return removed;
}

export async function clearAllSampleCaches(): Promise<number> {
	if (typeof caches === 'undefined') return 0;
	const cache = await caches.open(SAMPLE_CACHE_NAME);
	const keys = await cache.keys();
	await caches.delete(SAMPLE_CACHE_NAME);
	return keys.length;
}

export async function clearAppAndSampleCaches(): Promise<void> {
	if (typeof caches === 'undefined') return;
	const names = await caches.keys();
	await Promise.all(
		names
			.filter((n) => n.startsWith('swara-'))
			.map((n) => caches.delete(n))
	);
}

export async function getStorageEstimate(): Promise<{ usageBytes: number; quotaBytes: number } | null> {
	if (typeof navigator === 'undefined' || !navigator.storage?.estimate) return null;
	try {
		const est = await navigator.storage.estimate();
		return { usageBytes: est.usage ?? 0, quotaBytes: est.quota ?? 0 };
	} catch {
		return null;
	}
}

export function formatBytes(bytes: number): string {
	if (bytes <= 0) return '0 B';
	const units = ['B', 'KB', 'MB', 'GB'];
	const i = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
	return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}
