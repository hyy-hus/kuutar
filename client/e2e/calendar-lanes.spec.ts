import { expect, test } from "./fixtures";
import { adminApi, createBookableRoom, daysFromNow, uniqueSuffix } from "./helpers";

/** The resources view's name for an hour cell, formatted like the app formats English dates */
const cellName = (resource: string, date: Date) =>
	`New booking: ${resource}, ${new Intl.DateTimeFormat("en-GB", {
		day: "numeric",
		month: "numeric",
		year: "numeric",
		hour: "2-digit",
		minute: "2-digit",
	}).format(date)}`;

test("the resources view shows an empty lane per room and books the clicked one", async ({
	page,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room: first } = await createBookableRoom(api, `${suffix}-a`);
	const { room: second } = await createBookableRoom(api, `${suffix}-b`);
	const slot = daysFromNow(2, 10);
	const day = slot.toLocaleDateString("sv-SE"); // YYYY-MM-DD

	await page.goto(
		`/calendar?view=resources&start=${day}&resources=${first.id},${second.id}`,
	);

	// Both rooms get a lane although neither has bookings
	await expect(page.getByRole("link", { name: first.name })).toBeVisible();
	await expect(page.getByRole("link", { name: second.name })).toBeVisible();

	await page.getByRole("button", { name: cellName(second.name, slot) }).dblclick();

	// The form opens for the second room only
	await expect(page).toHaveURL(/\/reservations\/create/);
	const search = decodeURIComponent(new URL(page.url()).search);
	expect(search).toContain(second.id);
	expect(search).not.toContain(first.id);
	await expect(page.getByText("No overlapping bookings.")).toBeVisible();
});
