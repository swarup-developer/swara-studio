import { base } from '$app/paths';

export const AUTH_TOKEN_KEY = 'swara-auth-token';

export interface AuthUser {
	username: string;
	display_name: string;
	role: string;
	auth_provider?: string;
	has_password?: boolean;
	created_at?: number;
}

export function getStoredToken(): string | null {
	if (typeof localStorage === 'undefined') return null;
	try {
		return localStorage.getItem(AUTH_TOKEN_KEY);
	} catch {
		return null;
	}
}

export const AUTH_CHANGE_KEY = 'swara-session-change';

function notifyAuthChange() {
	try {
		localStorage.setItem(AUTH_CHANGE_KEY, crypto.randomUUID());
	} catch {
		// Focus refresh also covers browsers with storage disabled.
	}
	window.dispatchEvent(new Event('swara-auth-changed'));
}

export function setStoredToken(_token: string) {
	if (typeof localStorage === 'undefined') return;
	// Session is now stored in an HttpOnly; Secure; SameSite=Lax cookie set by the server.
	try {
		localStorage.removeItem(AUTH_TOKEN_KEY);
	} catch {
		// ignore
	}
	notifyAuthChange();
}

export function clearStoredToken() {
	if (typeof localStorage === 'undefined') return;
	try {
		localStorage.removeItem(AUTH_TOKEN_KEY);
	} catch {
		// ignore
	}
	notifyAuthChange();
}

export interface AuthStatus {
	user: AuthUser | null;
	transientError: boolean;
}

export async function fetchAuthStatus(): Promise<AuthStatus> {
	const legacyToken = getStoredToken();
	const headers: Record<string, string> = {};
	if (legacyToken) headers.Authorization = `Bearer ${legacyToken}`;
	try {
		const res = await fetch(`${base}/api/auth/me`, {
			headers,
			credentials: 'same-origin',
			cache: 'no-store',
			signal: AbortSignal.timeout(8000)
		});
		if (!res.ok) {
			if (res.status === 401) {
				if (legacyToken) clearStoredToken();
				return { user: null, transientError: false };
			}
			return { user: null, transientError: true };
		}
		const user = (await res.json()) as AuthUser;
		return { user, transientError: false };
	} catch {
		return { user: null, transientError: true };
	}
}

export async function fetchCurrentUser(): Promise<AuthUser | null> {
	return (await fetchAuthStatus()).user;
}

export async function logoutCurrentUser(): Promise<boolean> {
	const legacyToken = getStoredToken();
	const headers: Record<string, string> = {};
	if (legacyToken) headers.Authorization = `Bearer ${legacyToken}`;
	try {
		const res = await fetch(`${base}/api/auth/logout`, {
			method: 'POST',
			headers,
			credentials: 'same-origin',
			signal: AbortSignal.timeout(8000)
		});
		if (!res.ok) return false;
		clearStoredToken();
		return true;
	} catch {
		return false;
	}
}
