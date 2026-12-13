import {
	type APIRequestContext,
	type Browser,
	expect,
	type Page,
	test,
} from "@playwright/test";

/** The e2e API server started by start-server.sh */
export const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;
/** The admin that start-server.sh seeds into the empty e2e database */
export const ADMIN = { email: "admin@localhost", password: "Admin" };
/** Password for the members the tests create */
export const MEMBER_PASSWORD = "member-password";

/** Makes names and emails unique, so tests never see each other's data */
export const uniqueSuffix = () =>
	`${Date.now()}-${Math.floor(Math.random() * 1000)}`;

export type AuthHeaders = { Authorization: string };

/** Signs in through the API and returns the bearer header */
export async function authHeaders(
	request: APIRequestContext,
	email = ADMIN.email,
	password = ADMIN.password,
): Promise<AuthHeaders> {
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email, password },
	});
	expect(login.ok(), `login ${email}: ${await login.text()}`).toBe(true);
	return { Authorization: `Bearer ${(await login.json()).access_token}` };
}

/**
 * API calls as the admin, for setting up data faster than through the UI. Every call must
 * succeed; a failure reports the method, path and response body.
 */
export async function adminApi(request: APIRequestContext) {
	const headers = await authHeaders(request);
	const send = async (
		method: "post" | "patch" | "put",
		path: string,
		data: object,
		auth: AuthHeaders = headers,
	) => {
		const res = await request[method](`${API_URL}${path}`, {
			headers: auth,
			data,
		});
		expect(res.ok(), `${method.toUpperCase()} ${path}: ${await res.text()}`).toBe(
			true,
		);
		return res.json();
	};
	return {
		headers,
		send,
		post: (path: string, data: object, auth?: AuthHeaders) =>
			send("post", path, data, auth),
		put: (path: string, data: object, auth?: AuthHeaders) =>
			send("put", path, data, auth),
	};
}

export type AdminApi = Awaited<ReturnType<typeof adminApi>>;

/** Fills in the password sign-in dialog on a page that shows the "Sign in" button */
export async function signInWithPassword(
	page: Page,
	email: string,
	password = MEMBER_PASSWORD,
) {
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	// The dialog opens on the email-code form; switch to password sign-in
	await page.getByRole("button", { name: "Sign in with password" }).click();
	await page.getByLabel("Email").fill(email);
	await page.getByLabel("Password").fill(password);
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	await expect(page.getByRole("button", { name: "User account" })).toBeVisible();
}

/** A logged-out browser context with the project's base URL and locale */
export async function guestPage(browser: Browser) {
	const { baseURL, locale } = test.info().project.use;
	const context = await browser.newContext({
		baseURL,
		locale,
		storageState: { cookies: [], origins: [] },
	});
	return context.newPage();
}

/** A browser of its own, signed in as the given user next to the admin's `page` */
export async function signedInPage(
	browser: Browser,
	email: string,
	password = MEMBER_PASSWORD,
) {
	const page = await guestPage(browser);
	await page.goto("/");
	await signInWithPassword(page, email, password);
	return page;
}

/** Creates a member in the given groups and returns the API's user */
export async function createMember(
	api: Pick<AdminApi, "post">,
	name: string,
	suffix: string,
	groupIds: string[],
) {
	return api.post("/users", {
		group_ids: groupIds,
		name: `${name} ${suffix}`,
		email: `${name.toLowerCase().replaceAll(" ", "-")}-${suffix}@example.com`,
		password: MEMBER_PASSWORD,
		language: "en",
	});
}

/**
 * A group, a collection with one room and a member of the group: the smallest setup in
 * which a member can book. `room` takes extra resource fields, e.g. `{ auto_confirm: true }`.
 */
export async function createBookableRoom(
	api: AdminApi,
	suffix: string,
	room: object = {},
) {
	const group = await api.post("/groups", { name: `Group ${suffix}` });
	const collection = await api.post("/collections", {
		name: `Collection ${suffix}`,
	});
	const resource = await api.post("/resources", {
		collection_id: collection.id,
		name: `Room ${suffix}`,
		...room,
	});
	const member = await createMember(api, "Member", suffix, [group.id]);
	return { group, collection, room: resource, member };
}

/** Local `hour`:00 on the day `days` from today */
export function daysFromNow(days: number, hour: number) {
	const date = new Date();
	date.setDate(date.getDate() + days);
	date.setHours(hour, 0, 0, 0);
	return date;
}

/** One occurrence of `hours` hours on a resource, in the API's shape */
export function occurrence(resourceId: string, start: Date, hours = 1) {
	return {
		resource_id: resourceId,
		start_time: start.toISOString(),
		end_time: new Date(start.getTime() + hours * 3600_000).toISOString(),
	};
}

/** YYYY-MM-DDTHH:mm in local time, the format of the booking form's search params */
export function dateTimeLocal(date: Date) {
	const pad = (n: number) => String(n).padStart(2, "0");
	return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
