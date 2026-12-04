import { expect, test } from "./fixtures";

const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;

test("admin sets a default booking window that limits members", async ({
	page,
	request,
}) => {
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email: "admin@localhost", password: "Admin" },
	});
	const { access_token } = await login.json();
	const admin = { Authorization: `Bearer ${access_token}` };
	const post = async (path: string, data: object, headers = admin) => {
		const res = await request.post(`${API_URL}${path}`, { headers, data });
		return { ok: res.ok(), status: res.status(), body: await res.json() };
	};

	try {
		await page.goto("/admin/settings");
		await page.getByRole("button", { name: "Rolling" }).click();
		await page.getByLabel("Days ahead").fill("3");
		await page.getByRole("button", { name: "Save Changes" }).click();
		await expect(page.getByText("Settings saved.")).toBeVisible();
		await expect(page.getByText(/Reservations are open until/)).toBeVisible();

		// A member can book inside the window but not past it
		const group = await post("/groups", { name: `Window group ${suffix}` });
		const collection = await post("/collections", { name: `Window ${suffix}` });
		const room = await post("/resources", {
			collection_id: collection.body.id,
			name: `Window room ${suffix}`,
		});
		const email = `window-${suffix}@example.com`;
		await post("/users", {
			group_ids: [group.body.id],
			name: `Window member ${suffix}`,
			email,
			password: "member-password",
			language: "en",
		});
		const memberLogin = await request.post(`${API_URL}/auth/login`, {
			data: { email, password: "member-password" },
		});
		const member = {
			Authorization: `Bearer ${(await memberLogin.json()).access_token}`,
		};
		const book = (days: number) => {
			const start = new Date(Date.now() + days * 24 * 60 * 60 * 1000);
			return post(
				"/reservations",
				{
					title: `In ${days} days`,
					occurrences: [
						{
							resource_id: room.body.id,
							start_time: start.toISOString(),
							end_time: new Date(start.getTime() + 3600_000).toISOString(),
						},
					],
				},
				member,
			);
		};
		expect((await book(1)).ok).toBe(true);
		const tooFar = await book(10);
		expect(tooFar.status).toBe(400);
		expect(tooFar.body.error).toContain("voi tällä hetkellä varata vain");
	} finally {
		// Other tests expect no limit
		await request.put(`${API_URL}/settings/booking`, {
			headers: admin,
			data: { booking_window: { type: "none" } },
		});
	}
});
