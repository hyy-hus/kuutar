import type { APIRequestContext } from "@playwright/test";
import { expect, test } from "./fixtures";

const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "3100"}`;

/** Today at `hour`:00 local time, so it always falls in the current week */
const today = (hour: number) => {
	const d = new Date();
	d.setHours(hour, 0, 0, 0);
	return d;
};

/** A room with two confirmed reservations today (one printed) and a request far ahead */
async function setUp(request: APIRequestContext) {
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const login = await request.post(`${API_URL}/auth/login`, {
		data: { email: "admin@localhost", password: "Admin" },
	});
	expect(login.ok()).toBe(true);
	const { access_token } = await login.json();
	const headers = { Authorization: `Bearer ${access_token}` };

	const send = async (method: "post" | "patch", path: string, data: object) => {
		const res = await request[method](`${API_URL}${path}`, { headers, data });
		expect(res.ok(), `${method} ${path}: ${await res.text()}`).toBe(true);
		return res.json();
	};

	const collection = await send("post", "/collections", {
		name: `Schedule ${suffix}`,
	});
	const room = await send("post", "/resources", {
		collection_id: collection.id,
		name: `Schedule room ${suffix}`,
	});
	const reserve = (title: string, start: Date, status: string) =>
		send("post", "/reservations", {
			title,
			status,
			occurrences: [
				{
					resource_id: room.id,
					start_time: start.toISOString(),
					end_time: new Date(start.getTime() + 60 * 60 * 1000).toISOString(),
				},
			],
		});

	const printed = await reserve(`Printed ${suffix}`, today(10), "confirmed");
	await send("patch", `/reservations/${printed.id}`, { mark_printed: true });
	const unprinted = await reserve(`Unprinted ${suffix}`, today(12), "confirmed");
	const farAhead = new Date(Date.now() + 400 * 24 * 60 * 60 * 1000);
	await reserve(`Far ahead ${suffix}`, farAhead, "pending");

	return { suffix, roomId: room.id as string, unprintedId: unprinted.id };
}

test("the approval queue has no end date", async ({ page, request }) => {
	const { suffix, roomId } = await setUp(request);
	// More than a year ahead: outside any period the page used to show
	await page.goto(`/admin/dashboard?resources=${roomId}`);
	await expect(
		page.getByRole("link", { name: `Far ahead ${suffix}` }),
	).toBeVisible();
});

test("the schedule shows the week and prints the unprinted contracts", async ({
	page,
	request,
}) => {
	const { suffix, roomId, unprintedId } = await setUp(request);
	await page.goto(`/admin/schedule?resources=${roomId}`);

	const printedRow = page
		.getByRole("row")
		.filter({ has: page.getByRole("link", { name: `Printed ${suffix}` }) });
	const unprintedRow = page
		.getByRole("row")
		.filter({ has: page.getByRole("link", { name: `Unprinted ${suffix}` }) });
	await expect(printedRow.getByText("Printed", { exact: true })).toBeVisible();
	await expect(unprintedRow.getByText("Printed", { exact: true })).toHaveCount(0);

	// Only the unprinted contract is printed, and it is marked printed afterwards
	const popupPromise = page.waitForEvent("popup");
	await page.getByRole("button", { name: "Print unprinted (1)" }).click();
	const popup = await popupPromise;
	expect(new URL(popup.url()).searchParams.get("reservation_ids")).toBe(
		unprintedId,
	);
	await popup.close();
	await expect(
		page.getByRole("button", { name: "Print unprinted (0)" }),
	).toBeDisabled();
	await expect(unprintedRow.getByText("Printed", { exact: true })).toBeVisible();

	// A month holds the same reservations
	await page.getByLabel("Period length").selectOption("1");
	await expect(page).toHaveURL(/period=month/);
	await expect(
		page.getByRole("link", { name: `Unprinted ${suffix}` }),
	).toBeVisible();
});
