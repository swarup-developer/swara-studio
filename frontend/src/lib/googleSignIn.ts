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
			const frame = slot.querySelector<HTMLIFrameElement>('iframe');
			const button = slot.querySelector<HTMLElement>('button, [role="button"]');
			const visible = (element: HTMLElement | null) => {
				if (!element || !element.isConnected) return false;
				const rect = element.getBoundingClientRect();
				if (rect.width < 1 || rect.height < 1) return false;
				for (let node: HTMLElement | null = element; node; node = node.parentElement) {
					const style = getComputedStyle(node);
					if (style.visibility !== 'visible' || Number(style.opacity) === 0 || node.hidden) return false;
				}
				return true;
			};
			return Boolean(frame?.src.startsWith('https://accounts.google.com/gsi/') && visible(frame)) ||
				visible(button);
		};
		const cleanup = () => {
			observer.disconnect();
			window.clearInterval(poll);
			window.clearTimeout(timer);
			signal.removeEventListener('abort', abort);
		};
		const abort = () => {
			cleanup();
			reject(new Error('Google sign-in cancelled.'));
		};
		const check = () => {
			if (rendered()) {
				cleanup();
				resolve();
			}
		};
		const observer = new MutationObserver(check);
		const poll = window.setInterval(check, 150);
		const timer = window.setTimeout(() => {
			cleanup();
			reject(new Error('Google did not display the sign-in button.'));
		}, timeoutMs);
		if (signal.aborted) { abort(); return; }
		if (rendered()) { cleanup(); resolve(); return; }
		signal.addEventListener('abort', abort, { once: true });
		observer.observe(slot, { childList: true, subtree: true, attributes: true });
	});
}
