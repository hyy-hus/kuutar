import createClient, { type Middleware } from "openapi-fetch";
import { recordApiError } from "#/utils/errorLog";
import {
	clearTokens,
	endImpersonation,
	getAccessToken,
	getAccessTokenExpiry,
	getRefreshToken,
	storeTokens,
} from "#/utils/tokens";
import type { paths } from "./schema";

const getBaseUrl = () => {
	if (import.meta.env.VITE_API_URL) {
		return import.meta.env.VITE_API_URL.replace(/\/$/, "");
	}

	if (typeof window !== "undefined" && window.location?.origin) {
		return window.location.origin;
	}

	return "http://127.0.0.1:8080";
};

const baseUrl = getBaseUrl();

/** The API's address, for links that leave the app (e.g. the calendar feed) */
export const apiBaseUrl = baseUrl;

export const api = createClient<paths>({ baseUrl });

// Helper to programmatically trigger the auth popover
export const openAuthDialog = () => {
	if (typeof window !== "undefined") {
		window.dispatchEvent(new CustomEvent("kuutar:open-auth-dialog"));
	}
};

let refreshPromise: Promise<boolean> | null = null;

/** Held while a tab refreshes, so tabs sharing the refresh token rotate it one at a time */
const REFRESH_LOCK = "kuutar-auth-refresh";

/** Endpoints that hand out tokens; they never wait for a refresh first */
const TOKEN_ENDPOINTS = [
	"/auth/login",
	"/auth/register",
	"/auth/otp/",
	"/auth/refresh",
	"/auth/logout",
];

type RefreshResult = "ok" | "rejected" | "network-error";

async function postRefresh(refreshToken: string): Promise<RefreshResult> {
	try {
		const res = await fetch(`${baseUrl}/auth/refresh`, {
			method: "POST",
			headers: { "Content-Type": "application/json" },
			body: JSON.stringify({ refresh_token: refreshToken }),
		});
		if (res.ok) {
			const data = await res.json();
			if (data.access_token) {
				storeTokens(data);
				return "ok";
			}
		}
		return "rejected";
	} catch (e) {
		console.error("Token refresh failed", e);
		return "network-error";
	}
}

async function refreshInLock(): Promise<boolean> {
	const refreshToken = getRefreshToken();
	if (!refreshToken) return false;
	const hadAccessToken = getAccessToken() !== null;

	let result = await postRefresh(refreshToken);
	// Another tab rotated the shared token while this request was in flight (only possible
	// without `navigator.locks`); its new token is stored, so try once more with that
	const current = getRefreshToken();
	if (result === "rejected" && current && current !== refreshToken) {
		result = await postRefresh(current);
	}

	if (result === "ok") {
		// The first refresh after a page load only fetches this tab's access token; later
		// ones can change what the API returns (e.g. a new role)
		if (hadAccessToken) {
			window.dispatchEvent(new CustomEvent("kuutar:token-refreshed"));
		}
		return true;
	}
	// Network error: keep the tokens so a later attempt can still succeed
	if (result === "network-error") return false;

	// An admin acting as a user whose session ran out (one-hour cap, or the admin lost their
	// role) goes back to their own session. The failed request is not retried, so nothing
	// meant for the user is sent as the admin.
	const userId = endImpersonation();
	if (userId) {
		window.dispatchEvent(
			new CustomEvent("kuutar:impersonation-ended", { detail: { userId } }),
		);
		return false;
	}

	clearTokens();
	return false;
}

/**
 * Gets a new access token for this tab with the stored refresh token, which rotates. The
 * refresh token is read inside a lock shared by the tabs, so each tab uses the one the
 * previous tab got instead of replaying a rotated one.
 */
export async function refreshAuthToken(): Promise<boolean> {
	if (typeof window === "undefined") return false;
	if (typeof navigator !== "undefined" && navigator.locks) {
		return navigator.locks.request(REFRESH_LOCK, refreshInLock);
	}
	return refreshInLock();
}

/** Starts a refresh, or joins the one this tab already has in flight */
function sharedRefresh(): Promise<boolean> {
	if (!refreshPromise) {
		refreshPromise = refreshAuthToken().finally(() => {
			refreshPromise = null;
		});
	}
	return refreshPromise;
}

function needsRefresh(now = Date.now()): boolean {
	if (!getRefreshToken()) return false;
	const expiry = getAccessTokenExpiry();
	return getAccessToken() === null || expiry === null || expiry <= now;
}

const authMiddleware: Middleware = {
	async onRequest({ request }) {
		if (typeof window !== "undefined") {
			// Get this tab's access token on the first request after a page load, and refresh
			// an expired one up front, so optional-auth endpoints never see a stale token
			const path = new URL(request.url, baseUrl).pathname;
			const isTokenEndpoint = TOKEN_ENDPOINTS.some((p) => path.includes(p));
			if (!isTokenEndpoint && needsRefresh()) {
				await sharedRefresh();
			}
			const token = getAccessToken();
			if (token) {
				request.headers.set("Authorization", `Bearer ${token}`);
			}
		}
		return request;
	},
	async onResponse({ request, response }) {
		// If 401 occurs on non-auth requests, attempt silent refresh once and retry
		if (response.status === 401 && !request.url.includes("/auth/")) {
			const refreshed = await sharedRefresh();
			if (refreshed) {
				const newToken = getAccessToken();
				const headers = new Headers(request.headers);
				if (newToken) {
					headers.set("Authorization", `Bearer ${newToken}`);
				}

				const targetUrl = request.url.startsWith("http")
					? request.url
					: new URL(request.url, baseUrl).toString();

				return fetch(targetUrl, {
					method: request.method,
					headers,
					body: request.body,
					// @ts-expect-error duplex required for streaming request bodies in modern fetch specs
					duplex: "half",
				});
			}
		}
		return response;
	},
};

/** Remembers failed calls for bug reports (see `utils/errorLog`) */
const errorLogMiddleware: Middleware = {
	onResponse({ request, response, schemaPath }) {
		if (!response.ok)
			recordApiError(request.method, schemaPath, response.status);
		return undefined;
	},
	onError({ request, schemaPath }) {
		recordApiError(request.method, schemaPath, 0);
		return undefined;
	},
};

// onResponse runs in reverse order, so the log sees the response after any token-refresh retry
api.use(errorLogMiddleware, authMiddleware);
