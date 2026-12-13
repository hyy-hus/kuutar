import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	createMember,
	daysFromNow,
	guestPage,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member finds a person, their bookings and filters the calendar by them", async ({
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { group, room, member } = await createBookableRoom(api, suffix);
	const booker = await createMember(api, "Booker", suffix, [group.id]);
	const other = await createMember(api, "Other", suffix, [group.id]);
	const mine = `Choir practice ${suffix}`;
	const theirs = `Band rehearsal ${suffix}`;
	await api.post("/reservations", {
		user_id: booker.id,
		title: mine,
		status: "confirmed",
		occurrences: [occurrence(room.id, daysFromNow(1, 10))],
	});
	await api.post("/reservations", {
		user_id: other.id,
		title: theirs,
		status: "confirmed",
		occurrences: [occurrence(room.id, daysFromNow(1, 14))],
	});

	const page = await signedInPage(browser, member.email);
	await page
		.getByPlaceholder("Search bookings, spaces and people")
		.fill(booker.name);
	await page.getByRole("button", { name: booker.name }).click();

	// The person page: their upcoming bookings
	await expect(page.getByRole("heading", { name: booker.name })).toBeVisible();
	await expect(page.getByText(mine)).toBeVisible();
	await expect(page.getByText(theirs)).toHaveCount(0);

	// The calendar shows only theirs, until the filter is cleared
	const event = (title: string) =>
		page.getByRole("link", { name: new RegExp(`^${title}`) });
	await page.getByRole("link", { name: "Show in calendar" }).click();
	await expect(page.getByText(`Booked by: ${booker.name}`)).toBeVisible();
	await expect(event(mine)).toBeVisible();
	await expect(event(theirs)).toHaveCount(0);
	await page.getByRole("button", { name: "Show everyone's bookings" }).click();
	await expect(
		page.getByRole("button", { name: "Booked by", exact: true }),
	).toBeVisible();
	await expect(event(theirs)).toBeVisible();
	await expect(event(mine)).toBeVisible();

	// The filter also picks a person by name
	await page.getByRole("button", { name: "Booked by", exact: true }).click();
	await page.getByLabel("Show one person's bookings").fill(other.name);
	await page.getByRole("button", { name: other.name }).click();
	await expect(event(theirs)).toBeVisible();
	await expect(event(mine)).toHaveCount(0);

	// Guests cannot look people up
	const guest = await guestPage(browser);
	await guest.goto("/calendar");
	await expect(guest.getByPlaceholder("Search bookings and spaces")).toBeVisible();
	await expect(
		guest.getByRole("button", { name: "Booked by", exact: true }),
	).toHaveCount(0);
});
