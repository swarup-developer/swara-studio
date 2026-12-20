/** Load Google's hosted Identity Services SDK once, with a retryable timeout. */
export const GOOGLE_SCRIPT_URL = 'https://accounts.google.com/gsi/client';

export interface GoogleIdentity {
	initialize(options: {
		client_id: string;
		callback: (response: { credential: string }) => void;
		auto_select?: boolean;
	}): void;
	renderButton(element: HTMLElement, options: Record<string, unknown>): void;
}

type GoogleWindow = Window & { google?: { accounts?: { id?: GoogleIdentity } } };

let pending: Promise<GoogleIdentity> | undefined;

export function loadGoogleIdentity(timeoutMs = 12_000): Promise<GoogleIdentity> {
	const current = () => (window as GoogleWindow).google?.accounts?.id;
	const loaded = current();
	if (loaded) return Promise.resolve(loaded);
	if (pending) return pending;

	const loading = new Promise<GoogleIdentity>((resolve, reject) => {
		let script = document.querySelector<HTMLScriptElement>(`script[src="${GOOGLE_SCRIPT_URL}"]`);
		const existing = Boolean(script);
		if (!script) {
			script = document.createElement('script');
			script.src = GOOGLE_SCRIPT_URL;
			script.async = true;
		}
		const target = script;
		const finish = (error?: Error) => {
			window.clearTimeout(timer);
			target.removeEventListener('load', onLoad);
			target.removeEventListener('error', onError);
			const identity = current();
			if (identity) resolve(identity);
			else {
				target.remove();
				reject(error ?? new Error('Google Identity Services did not initialize.'));
			}
		};
		const onLoad = () => finish();
		const onError = () => finish(new Error('The Google sign-in library could not be loaded.'));
		const timer = window.setTimeout(() => finish(new Error('Google sign-in timed out.')), timeoutMs);
		target.addEventListener('load', onLoad, { once: true });
		target.addEventListener('error', onError, { once: true });
		if (!existing) document.head.appendChild(target);
	});
	pending = loading.finally(() => { pending = undefined; });
	return pending;
}

export function waitForGoogleButton(slot: HTMLElement, signal: AbortSignal, timeoutMs = 10_000): Promise<void> {
	return new Promise((resolve, reject) => {
		const rendered = () => {
			const iframe = slot.querySelector<HTMLIFrameElement>('iframe');
			if (iframe && iframe.src.includes('accounts.google.com/gsi')) return true;
			const btn = slot.querySelector<HTMLElement>('button, [role="button"]');
			if (btn) {
				const rect = btn.getBoundingClientRect();
				return rect.width > 0 && rect.height > 0;
			}
			return false;
		};
		const cleanup = () => {
			observer.disconnect();
			window.clearTimeout(timer);
			signal.removeEventListener('abort', abort);
		};
		const abort = () => {
			cleanup();
			reject(new Error('Google sign-in cancelled.'));
		};
		const observer = new MutationObserver(() => {
			if (rendered()) {
				cleanup();
				resolve();
			}
		});
		const timer = window.setTimeout(() => {
			cleanup();
			reject(new Error('Google did not display the sign-in button.'));
		}, timeoutMs);
		if (signal.aborted) { abort(); return; }
		if (rendered()) { cleanup(); resolve(); return; }
		signal.addEventListener('abort', abort, { once: true });
		observer.observe(slot, { childList: true, subtree: true });
	});
}
