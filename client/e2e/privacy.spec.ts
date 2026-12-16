import { readFile } from "node:fs/promises";
import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	daysFromNow,
	occurrence,
	uniqueSuffix,
} from "./helpers";

test("an admin finds everything stored about a person and exports it", async ({
	page,
	request,
}) => {
	const api = await adminApi(request);
	const suffix = uniqueSuffix();
	const { room, member } = await createBookableRoom(api, suffix);
	// The admin books for someone and names the member as the contact
	const title = `Board meeting ${suffix}`;
	const booking = await api.post("/reservations", {
		title,
		status: "confirmed",
		contact_person: member.name,
		contact_email: member.email,
		occurrences: [occurrence(room.id, daysFromNow(2, 12))],
	});

	// From the user's page to their report
	await page.goto(`/admin/users/${member.id}`);
	await page.getByRole("link", { name: "Show personal data" }).click();
	await expect(page).toHaveURL(`/admin/privacy/${member.id}`);
	await expect(page.getByRole("heading", { name: member.name })).toBeVisible();
	await expect(
		page.getByRole("heading", { name: /Contact on other people's bookings/ }),
	).toBeVisible();
	await expect(page.getByRole("link", { name: title })).toBeVisible();

	// The report downloads as JSON for an access request
	const download = page.waitForEvent("download");
	await page.getByRole("button", { name: "Download JSON" }).click();
	const file = await download;
	expect(file.suggestedFilename()).toMatch(
		new RegExp(`^kuutar-${member.id}-\\d{4}-\\d{2}-\\d{2}\\.json$`),
	);
	const report = JSON.parse(await readFile(await file.path(), "utf8"));
	expect(report.profile.email).toBe(member.email);
	expect(report.contact_on_other_bookings[0].id).toBe(booking.id);

	// Searching by email finds the account and the contact on the admin's booking
	await page.goto("/admin/privacy");
	await page.getByLabel("Search for a person").fill(member.email);
	await expect(page).toHaveURL(/q=/);
	const account = page.getByRole("link", { name: new RegExp(member.name) });
	await expect(account).toBeVisible();
	const mention = page
		.getByRole("listitem")
		.filter({ hasText: "Booking · Contact email" });
	await expect(mention).toHaveCount(1);
	await expect(mention.locator("mark")).toHaveText(member.email);
	await mention.getByRole("link", { name: "Open booking" }).click();
	await expect(page).toHaveURL(`/reservations/${booking.id}`);

	// Both lookups are in the audit log
	await page.goto("/admin/audit?type=privacy");
	await expect(page.getByText("Searched personal data").first()).toBeVisible();
});
