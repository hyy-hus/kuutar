import type { APIRequestContext, Browser } from "@playwright/test";
import { expect, test } from "./fixtures";

const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;
const PASSWORD = "member-password";

async function api(request: APIRequestContext) {
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email: "admin@localhost", password: "Admin" },
	});
	const headers = { Authorization: `Bearer ${(await login.json()).access_token}` };
	return async (path: string, data: object, auth = headers) => {
		const res = await request.post(`${API_URL}${path}`, { headers: auth, data });
		expect(res.ok(), `POST ${path}: ${await res.text()}`).toBe(true);
		return res.json();
	};
}

async function signedInPage(browser: Browser, email: string) {
	const { baseURL, locale } = test.info().project.use;
	const context = await browser.newContext({
		baseURL,
		locale,
		storageState: { cookies: [], origins: [] },
	});
	const page = await context.newPage();
	await page.goto("/");
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	await page.getByRole("button", { name: "Sign in with password" }).click();
	await page.getByLabel("Email").fill(email);
	await page.getByLabel("Password").fill(PASSWORD);
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	await expect(page.getByRole("button", { name: "User account" })).toBeVisible();
	return page;
}

test("a moderator approves requests for their resource only", async ({
	page,
	browser,
	request,
}) => {
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const post = await api(request);

	const group = await post("/groups", { name: `Mod group ${suffix}` });
	const collection = await post("/collections", { name: `Mod ${suffix}` });
	const room = await post("/resources", {
		collection_id: collection.id,
		name: `Mod room ${suffix}`,
	});
	const other = await post("/resources", {
		collection_id: collection.id,
		name: `Other room ${suffix}`,
	});
	const user = (name: string) => ({
		group_ids: [group.id],
		name: `${name} ${suffix}`,
		email: `${name.toLowerCase()}-${suffix}@example.com`,
		password: PASSWORD,
		language: "en",
	});
	const moderator = await post("/users", user("Moderator"));
	const requester = await post("/users", user("Requester"));

	// The requester asks for both rooms
	const requesterLogin = await request.post(`${API_URL}/auth/login`, {
		data: { email: requester.email, password: PASSWORD },
	});
	const asRequester = {
		Authorization: `Bearer ${(await requesterLogin.json()).access_token}`,
	};
	const ask = (resourceId: string, title: string) => {
		const start = new Date(Date.now() + 5 * 24 * 3600_000);
		return post(
			"/reservations",
			{
				title,
				occurrences: [
					{
						resource_id: resourceId,
						start_time: start.toISOString(),
						end_time: new Date(start.getTime() + 3600_000).toISOString(),
					},
				],
			},
			asRequester,
		);
	};
	await ask(room.id, `Party ${suffix}`);
	await ask(other.id, `Elsewhere ${suffix}`);

	// The admin makes the moderator moderate the first room in the resource form
	await page.goto(`/resources/edit/${room.id}`);
	await page.getByRole("searchbox", { name: "Search users" }).fill(suffix);
	await page.getByLabel(`Moderator ${suffix} (${moderator.email})`).check();
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page).toHaveURL(new RegExp(`/resources/${room.id}$`));

	// The moderator sees the staff pages, and only their room's request
	const mod = await signedInPage(browser, moderator.email);
	await expect(mod.getByRole("link", { name: "Approvals" })).toBeVisible();
	await expect(mod.getByRole("link", { name: "Users" })).toHaveCount(0);
	await mod.getByRole("link", { name: "Approvals" }).click();
	const row = mod
		.getByRole("row")
		.filter({ has: mod.getByRole("link", { name: `Party ${suffix}` }) });
	await expect(row).toBeVisible();
	await expect(mod.getByRole("link", { name: `Elsewhere ${suffix}` })).toHaveCount(0);
	await row.getByRole("button", { name: "Approve" }).click();
	await expect(mod.getByRole("link", { name: `Party ${suffix}` })).toHaveCount(0);

	// Other admin pages stay closed
	await mod.goto("/admin/users");
	await expect(mod).toHaveURL(/\/$/);
	await mod.context().close();
});
