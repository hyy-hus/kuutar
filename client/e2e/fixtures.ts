import { test as base } from "@playwright/test";
import { ADMIN, API_URL } from "./helpers";

export { expect } from "@playwright/test";

/**
 * Every test starts signed in as the seeded admin with a session of its own. The refresh
 * token rotates on every page load, so a session saved once and shared between tests would
 * be revoked for reuse as soon as a later test replayed the rotated token.
 *
 * A file that needs a logged-out browser overrides this with
 * `test.use({ storageState: { cookies: [], origins: [] } })`.
 */
export const test = base.extend({
	storageState: async ({ playwright, baseURL }, use) => {
		const request = await playwright.request.newContext();
		const login = await request.post(`${API_URL}/auth/login`, { data: ADMIN });
		if (!login.ok()) {
			throw new Error(`Admin login failed: ${login.status()}`);
		}
		const { refresh_token } = await login.json();
		await request.dispose();
		await use({
			cookies: [],
			origins: [
				{
					origin: new URL(baseURL ?? "").origin,
					localStorage: [{ name: "refresh_token", value: refresh_token }],
				},
			],
		});
	},
});
