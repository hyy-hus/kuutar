import { expect, test } from "./fixtures";
import { adminApi, createBookableRoom, uniqueSuffix } from "./helpers";

test("the resources page shows which rooms are free right now", async ({
	page,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room: busy } = await createBookableRoom(api, `${suffix}-busy`);
	const { room: free } = await createBookableRoom(api, `${suffix}-free`);

	// A confirmed booking from half an hour ago for two hours
	const start = new Date(Date.now() - 30 * 60_000);
	start.setSeconds(0, 0);
	const end = new Date(start.getTime() + 2 * 3600_000);
	await api.post("/reservations", {
		title: `Ongoing ${suffix}`,
		status: "confirmed",
		occurrences: [
			{
				resource_id: busy.id,
				start_time: start.toISOString(),
				end_time: end.toISOString(),
			},
		],
	});

	await page.goto("/resources");
	const search = page.getByRole("searchbox", { name: "Search resources" });
	const card = (name: string) =>
		page.getByRole("link").filter({ has: page.getByRole("heading", { name }) });

	await search.fill(busy.name);
	await expect(card(busy.name).getByText(/^Busy until /)).toBeVisible();

	await search.fill(free.name);
	await expect(card(free.name).getByText("Free now")).toBeVisible();

	// The resource's own page shows the same
	await card(free.name).click();
	await expect(page.getByText("Free now")).toBeVisible();
});
