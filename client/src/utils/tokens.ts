/**
 * Token storage for the signed-in session, and for an admin acting as another user
 * (impersonation).
 *
 * The access token lives in memory only, so a script injected into the page cannot pick it
 * up from storage, and each tab gets its own by refreshing on load. The refresh token stays
 * in localStorage (shared by the tabs) until the API is on a same-site domain and can set it
 * as an httpOnly cookie (#110).
 *
 * While an admin acts as a user, the admin's refresh token is set aside and put back when
 * they return.
 */

const REFRESH = "refresh_token";
const STASH = "impersonator_tokens";
/** Where earlier versions kept the access token and its expiry */
const LEGACY_KEYS = ["access_token", "token_expires_at"];

export interface TokenResponse {
	access_token: string;
	refresh_token: string;
	expires_in?: number;
}

interface Stash {
	refresh_token: string | null;
	/** The user the admin was acting as, to return to their page */
	user_id: string;
}

let accessToken: string | null = null;
let expiresAt: number | null = null;

/** The access token of this tab, or null before the first refresh or login */
export function getAccessToken(): string | null {
	return accessToken;
}

/** When the access token expires (ms since the epoch), or null without one */
export function getAccessTokenExpiry(): number | null {
	return expiresAt;
}

export function getRefreshToken(): string | null {
	return localStorage.getItem(REFRESH);
}

export function storeTokens(tokens: TokenResponse, now = Date.now()) {
	accessToken = tokens.access_token;
	expiresAt = now + (tokens.expires_in ?? 900) * 1000;
	localStorage.setItem(REFRESH, tokens.refresh_token);
}

export function clearTokens() {
	accessToken = null;
	expiresAt = null;
	localStorage.removeItem(REFRESH);
}

/**
 * Removes what earlier versions stored: the access token and its expiry, and the admin's
 * access token in the impersonation stash. Sessions survive, since the refresh tokens stay.
 */
export function dropLegacyTokens() {
	for (const key of LEGACY_KEYS) localStorage.removeItem(key);
	const stash = readStash();
	if (stash) writeStash(stash);
}

export function isImpersonating(): boolean {
	return readStash() !== null;
}

/** Sets the admin's refresh token aside and switches to the tokens of `userId` */
export function beginImpersonation(userId: string, tokens: TokenResponse) {
	// Starting again from inside an impersonation must not overwrite the admin's token
	if (!isImpersonating()) {
		writeStash({ refresh_token: getRefreshToken(), user_id: userId });
	}
	storeTokens(tokens);
}

/**
 * Puts the admin's refresh token back; the next request refreshes their access token.
 * Returns the id of the user the admin was acting as, or null when no impersonation was
 * going on (the current tokens are then left alone).
 */
export function endImpersonation(): string | null {
	const stash = readStash();
	if (!stash) return null;
	clearTokens();
	if (stash.refresh_token) localStorage.setItem(REFRESH, stash.refresh_token);
	localStorage.removeItem(STASH);
	return stash.user_id;
}

function readStash(): Stash | null {
	const raw = localStorage.getItem(STASH);
	if (!raw) return null;
	try {
		const stash = JSON.parse(raw) as Partial<Stash> | null;
		if (typeof stash?.user_id !== "string") return null;
		return {
			refresh_token:
				typeof stash.refresh_token === "string" ? stash.refresh_token : null,
			user_id: stash.user_id,
		};
	} catch {
		return null;
	}
}

function writeStash(stash: Stash) {
	localStorage.setItem(STASH, JSON.stringify(stash));
}
