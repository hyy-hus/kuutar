// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const BASE = "http://api.test";

type Handler = (url: string, init: RequestInit | undefined) => Response;

/** Records every request the client makes; `/auth/refresh` is answered by `onRefresh` */
function stubFetch(onRefresh: (token: string) => Response) {
	const calls: { url: string; auth: string | null; body?: string }[] = [];
	const handler: Handler = (url, init) => {
		if (url.endsWith("/auth/refresh")) {
			const body = String(init?.body);
			calls.push({ url, auth: null, body });
			return onRefresh(JSON.parse(body).refresh_token);
		}
		return Response.json({ ok: true });
	};
	vi.stubGlobal(
		"fetch",
		vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
			if (input instanceof Request) {
				calls.push({
					url: input.url,
					auth: input.headers.get("Authorization"),
				});
				return handler(input.url, undefined);
			}
			return handler(String(input), init);
		}),
	);
	return calls;
}

function tokens(n: number) {
	return Response.json({
		access_token: `a${n}`,
		refresh_token: `r${n}`,
		expires_in: 900,
	});
}

/** A fresh copy of the client and token store, as after a page load */
async function load() {
	vi.resetModules();
	const client = await import("./client");
	const store = await import("#/utils/tokens");
	return { ...client, ...store };
}

beforeEach(() => {
	vi.stubEnv("VITE_API_URL", BASE);
	localStorage.clear();
});

afterEach(() => {
	vi.unstubAllGlobals();
	vi.unstubAllEnvs();
});

describe("api client tokens", () => {
	it("gets an access token with the refresh token before the first request", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch(() => tokens(2));
		const { api, getRefreshToken } = await load();
		const refreshed = vi.fn();
		window.addEventListener("kuutar:token-refreshed", refreshed);

		await api.GET("/users/me");

		expect(calls.map((c) => c.url)).toEqual([
			`${BASE}/auth/refresh`,
			`${BASE}/users/me`,
		]);
		expect(calls[1].auth).toBe("Bearer a2");
		expect(getRefreshToken()).toBe("r2");
		// Getting the first token after a load is no reason to refetch everything
		expect(refreshed).not.toHaveBeenCalled();
		window.removeEventListener("kuutar:token-refreshed", refreshed);
	});

	it("refreshes once for requests made at the same time", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch(() => tokens(2));
		const { api } = await load();

		await Promise.all([api.GET("/users/me"), api.GET("/resources")]);

		expect(calls.filter((c) => c.url.endsWith("/auth/refresh"))).toHaveLength(
			1,
		);
		expect(calls.filter((c) => c.auth === "Bearer a2")).toHaveLength(2);
	});

	it("signs out when the refresh token is refused", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch(() => new Response(null, { status: 401 }));
		const { api, getRefreshToken } = await load();

		await api.GET("/users/me");

		expect(getRefreshToken()).toBeNull();
		expect(calls[1].auth).toBeNull();
	});

	it("does not refresh in front of sign-in requests", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch(() => tokens(2));
		const { api } = await load();

		await api.POST("/auth/login", {
			body: { email: "user@example.test", password: "x" },
		});

		expect(calls.map((c) => c.url)).toEqual([`${BASE}/auth/login`]);
	});

	it("reads the refresh token inside the lock shared by the tabs", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch((token) =>
			token === "r5" ? tokens(6) : new Response(null, { status: 401 }),
		);
		// Another tab holds the lock and rotates the token before this tab gets it
		const request = vi.fn(async (_name: string, cb: () => Promise<boolean>) => {
			localStorage.setItem("refresh_token", "r5");
			return cb();
		});
		vi.stubGlobal("navigator", { ...navigator, locks: { request } });
		const { api } = await load();

		await api.GET("/users/me");

		expect(request).toHaveBeenCalledWith(
			"kuutar-auth-refresh",
			expect.any(Function),
		);
		expect(calls[0].body).toContain('"r5"');
		expect(calls[1].auth).toBe("Bearer a6");
	});

	it("without locks, retries once when another tab rotated the token meanwhile", async () => {
		localStorage.setItem("refresh_token", "r1");
		const calls = stubFetch((token) => {
			if (token === "r1") {
				// The other tab's refresh finished first
				localStorage.setItem("refresh_token", "r5");
				return new Response(null, { status: 401 });
			}
			return tokens(6);
		});
		vi.stubGlobal("navigator", { ...navigator, locks: undefined });
		const { api, getRefreshToken } = await load();

		await api.GET("/users/me");

		expect(calls.filter((c) => c.url.endsWith("/auth/refresh"))).toHaveLength(
			2,
		);
		expect(calls[2].auth).toBe("Bearer a6");
		expect(getRefreshToken()).toBe("r6");
	});
});
