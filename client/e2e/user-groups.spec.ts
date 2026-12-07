import { expect, test } from "./fixtures";

const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;
const PASSWORD = "member-password";

test("a second group gives a user that group's rooms", async ({
	page,
	browser,
	request,
}) => {
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email: "admin@localhost", password: "Admin" },
	});
	const headers = { Authorization: `Bearer ${(await login.json()).access_token}` };
	const post = async (path: string, data: object) => {
		const res = await request.post(`${API_URL}${path}`, { headers, data });
		expect(res.ok(), `POST ${path}: ${await res.text()}`).toBe(true);
		return res.json();
	};

	const choir = await post("/groups", { name: `Choir ${suffix}` });
	const band = await post("/groups", { name: `Band ${suffix}` });
	const collection = await post("/collections", { name: `Groups ${suffix}` });
	const room = await post("/resources", {
		collection_id: collection.id,
		name: `Band room ${suffix}`,
		is_public: false,
		reservation_restricted: true,
		visibility_group_ids: [band.id],
		group_ids: [band.id],
	});
	const email = `singer-${suffix}@example.com`;
	const user = await post("/users", {
		group_ids: [choir.id],
		name: `Singer ${suffix}`,
		email,
		password: PASSWORD,
		language: "en",
	});

	// The admin adds the band as a second group
	await page.goto(`/admin/users/edit/${user.id}`);
	await expect(page.getByLabel(`Choir ${suffix}`)).toBeChecked();
	await page.getByLabel(`Band ${suffix}`).check();
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page).toHaveURL(new RegExp(`/admin/users/${user.id}$`));
	await expect(page.getByText(`Band ${suffix}`, { exact: true })).toBeVisible();
	await expect(page.getByText(`Choir ${suffix}`, { exact: true })).toBeVisible();

	// The user now sees the band's room
	const { baseURL, locale } = test.info().project.use;
	const context = await browser.newContext({
		baseURL,
		locale,
		storageState: { cookies: [], origins: [] },
	});
	const singer = await context.newPage();
	await singer.goto("/");
	await singer.getByRole("button", { name: "Sign in", exact: true }).click();
	await singer.getByRole("button", { name: "Sign in with password" }).click();
	await singer.getByLabel("Email").fill(email);
	await singer.getByLabel("Password").fill(PASSWORD);
	await singer.getByRole("button", { name: "Sign in", exact: true }).click();
	await expect(singer.getByRole("button", { name: "User account" })).toBeVisible();
	await singer.goto("/reservations/create");
	await expect(
		singer.getByRole("button", { name: room.name, exact: true }),
	).toBeVisible();
	await context.close();
});
