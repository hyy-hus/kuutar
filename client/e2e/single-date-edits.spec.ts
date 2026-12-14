import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	daysFromNow,
	dateTimeLocal,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member edits one date of a weekly booking and cancels another", async ({
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room, member } = await createBookableRoom(api, suffix, {
		allow_recurring: true,
		auto_confirm: true,
	});
	const title = `Choir ${suffix}`;
	const first = daysFromNow(3, 18);
	const series = await api.post("/reservations", {
		user_id: member.id,
		title,
		status: "confirmed",
		contact_person: member.name,
		contact_email: member.email,
		contact_phone: "+358 40 000 0000",
		rrule: "FREQ=WEEKLY;COUNT=3",
		occurrences: [0, 1, 2].map((week) =>
			occurrence(
				room.id,
				new Date(first.getTime() + week * 7 * 24 * 3600_000),
				2,
			),
		),
	});

	const page = await signedInPage(browser, member.email);
	await page.goto(`/reservations/${series.id}`);
	await expect(page.getByText("Booked times and resources (3)")).toBeVisible();

	// Backing out of the form changes nothing
	await page.getByRole("link", { name: /^Edit the time/ }).first().click();
	await expect(page.getByRole("heading", { name: "Edit one date" })).toBeVisible();
	await page.getByRole("button", { name: "Cancel", exact: true }).click();
	await expect(page).toHaveURL(new RegExp(`/reservations/${series.id}$`));
	await expect(page.getByText("Booked times and resources (3)")).toBeVisible();

	// Move the first date two hours later: it becomes a booking of its own
	await page.getByRole("link", { name: /^Edit the time/ }).first().click();
	const moved = new Date(first.getTime() + 2 * 3600_000);
	await page.getByLabel("Start time").fill(dateTimeLocal(moved));
	await page
		.getByLabel("End time")
		.fill(dateTimeLocal(new Date(moved.getTime() + 2 * 3600_000)));
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page).toHaveURL(/\/reservations\/[0-9a-f-]+$/);
	expect(page.url()).not.toContain(series.id);
	await expect(page.getByText("Booked times and resources (1)")).toBeVisible();

	await page.goto(`/reservations/${series.id}`);
	await expect(page.getByText("Booked times and resources (2)")).toBeVisible();

	// Cancel the last date with a reason; the series keeps the other one
	await page.getByRole("button", { name: /^Cancel the time/ }).last().click();
	const dialog = page.getByRole("dialog");
	await dialog.getByRole("textbox").fill("Holiday");
	await dialog.getByRole("button", { name: "Cancel this date" }).click();
	await expect(dialog).toHaveCount(0);
	await expect(page.getByText("Booked times and resources (1)")).toBeVisible();
	await expect(page.getByText("Booking cancelled")).toHaveCount(0);
});
