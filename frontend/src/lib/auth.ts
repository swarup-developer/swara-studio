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

export function setStoredToken(token: string) {
	if (typeof localStorage === 'undefined') return;
	localStorage.setItem(AUTH_TOKEN_KEY, token);
	window.dispatchEvent(new Event('swara-auth-changed'));
}

export function clearStoredToken() {
	if (typeof localStorage === 'undefined') return;
	localStorage.removeItem(AUTH_TOKEN_KEY);
	window.dispatchEvent(new Event('swara-auth-changed'));
}

export async function fetchCurrentUser(): Promise<AuthUser | null> {
	const token = getStoredToken();
	if (!token) return null;
	try {
		const res = await fetch(`${base}/api/auth/me`, {
			headers: { Authorization: `Bearer ${token}` },
			cache: 'no-store',
			signal: AbortSignal.timeout(8000)
		});
		if (!res.ok) {
			if (res.status === 401 && getStoredToken() === token) clearStoredToken();
			return null;
		}
		const user = (await res.json()) as AuthUser;
		return getStoredToken() === token ? user : null;
	} catch {
		return null;
	}
}

export async function logoutCurrentUser(): Promise<void> {
	const token = getStoredToken();
	if (token) {
		try {
			await fetch(`${base}/api/auth/logout`, {
				method: 'POST',
				headers: { Authorization: `Bearer ${token}` }
			});
		} catch {
			// ignore network errors on logout
		}
	}
	if (getStoredToken() === token) clearStoredToken();
}
