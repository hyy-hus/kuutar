import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	daysFromNow,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

/** The week view's name for an hour cell, formatted like the app formats English dates */
const cellName = (date: Date) =>
	`New booking: ${new Intl.DateTimeFormat("en-GB", {
		day: "numeric",
		month: "numeric",
		year: "numeric",
		hour: "2-digit",
		minute: "2-digit",
	}).format(date)}`;

test("a member books a free slot from the calendar and an admin approves it", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	// Without auto_confirm a member's booking waits for approval
	const { room, member } = await createBookableRoom(api, suffix);
	const slot = daysFromNow(2, 10);
	const title = `Band practice ${suffix}`;

	// The member double-clicks the slot in a one-day view of the room's calendar
	const memberPage = await signedInPage(browser, member.email);
	const day = slot.toLocaleDateString("sv-SE"); // YYYY-MM-DD
	await memberPage.goto(
		`/calendar?view=days&days=1&start=${day}&resources=${room.id}`,
	);
	await memberPage.getByRole("button", { name: cellName(slot) }).dblclick();

	// The form opens with the room and the time filled in
	await expect(memberPage).toHaveURL(/\/reservations\/create/);
	await expect(memberPage.getByText("No overlapping bookings.")).toBeVisible();
	await memberPage.getByRole("textbox", { name: "Title", exact: true }).fill(title);
	await memberPage.getByRole("textbox", { name: "Contact person" }).fill(member.name);
	await memberPage.getByRole("textbox", { name: "Email", exact: true }).fill(member.email);
	await memberPage.getByRole("textbox", { name: "Phone number" }).fill("+358 40 000 0000");
	await memberPage.getByRole("button", { name: "Create booking" }).click();

	await expect(memberPage).toHaveURL(/\/reservations\/[0-9a-f-]+$/);
	await expect(memberPage.getByRole("heading", { name: title })).toBeVisible();
	await expect(memberPage.getByText("Pending", { exact: true })).toBeVisible();

	// The admin approves it from the approval queue
	await page.goto(`/admin/dashboard?resources=${room.id}`);
	const row = page
		.getByRole("row")
		.filter({ has: page.getByRole("link", { name: title }) });
	await row.getByRole("button", { name: "Approve" }).click();
	await expect(page.getByRole("link", { name: title })).toHaveCount(0);

	// The member sees the booking confirmed
	await memberPage.reload();
	await expect(memberPage.getByText("Confirmed", { exact: true })).toBeVisible();
	await memberPage.context().close();
});
