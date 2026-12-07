import { expect, test } from "./fixtures";

const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;
const PASSWORD = "member-password";
const DAY = 24 * 60 * 60 * 1000;

test("slots held by an upcoming round are explained instead of failing on save", async ({
	browser,
	request,
}) => {
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email: "admin@localhost", password: "Admin" },
	});
	const { access_token } = await login.json();
	const admin = { Authorization: `Bearer ${access_token}` };
	const post = async (path: string, data: object) => {
		const res = await request.post(`${API_URL}${path}`, {
			headers: admin,
			data,
		});
		expect(res.ok(), `${path}: ${await res.text()}`).toBe(true);
		return res.json();
	};

	const group = await post("/groups", { name: `Hall users ${suffix}` });
	const collection = await post("/collections", { name: `Halls ${suffix}` });
	const hall = await post("/resources", {
		collection_id: collection.id,
		name: `Hall ${suffix}`,
		blocks_only: true,
	});
	const slot = async (title: string, days: number) => {
		const start = new Date(Date.now() + days * DAY);
		start.setMinutes(0, 0, 0);
		await post("/reservable-blocks", {
			title,
			occurrences: [
				{
					resource_id: hall.id,
					start_time: start.toISOString(),
					end_time: new Date(start.getTime() + 2 * 3600_000).toISOString(),
				},
			],
		});
	};
	await slot(`Free slot ${suffix}`, 2);
	await slot(`Round slot ${suffix}`, 12);
	await post("/rounds", {
		name: `Spring ${suffix}`,
		applications_open_at: new Date(Date.now() + DAY).toISOString(),
		applications_close_at: new Date(Date.now() + 3 * DAY).toISOString(),
		period_start: new Date(Date.now() + 10 * DAY).toISOString(),
		period_end: new Date(Date.now() + 20 * DAY).toISOString(),
		max_pending_per_resource: 2,
		resource_ids: [hall.id],
		group_ids: [group.id],
	});
	const email = `hall-${suffix}@example.com`;
	await post("/users", {
		group_ids: [group.id],
		name: `Hall member ${suffix}`,
		email,
		password: PASSWORD,
		language: "en",
	});

	const { baseURL, locale } = test.info().project.use;
	const context = await browser.newContext({
		baseURL,
		locale,
		storageState: { cookies: [], origins: [] },
	});
	const member = await context.newPage();
	await member.goto("/");
	await member.getByRole("button", { name: "Sign in", exact: true }).click();
	await member.getByRole("button", { name: "Sign in with password" }).click();
	await member.getByLabel("Email").fill(email);
	await member.getByLabel("Password").fill(PASSWORD);
	await member.getByRole("button", { name: "Sign in", exact: true }).click();
	await expect(
		member.getByRole("button", { name: "User account" }),
	).toBeVisible();

	await member.goto("/reservations/create");
	await member.getByRole("button", { name: hall.name, exact: true }).click();

	// The round's slot is not offered; the notice says when to apply and what happens after
	await expect(
		member.getByText(`allocated in the booking round "Spring ${suffix}"`, {
			exact: false,
		}),
	).toBeVisible();
	await expect(member.getByText(/you can apply for them then/)).toBeVisible();
	await expect(
		member.getByText(/Slots still free after the round can be booked as usual/),
	).toBeVisible();
	await expect(member.getByText(`Free slot ${suffix}`)).toBeVisible();
	await expect(member.getByText(`Round slot ${suffix}`)).toHaveCount(0);
	await context.close();
});
