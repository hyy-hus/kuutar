import { expect, test } from "./fixtures";
import { adminApi, createBookableRoom, signedInPage, uniqueSuffix } from "./helpers";

const SETTINGS = "/feedback/settings";

// The setting is global; switch it off again so other tests never see the cards
test.afterEach(async ({ request }) => {
	const api = await adminApi(request);
	await api.put(SETTINGS, { reservation_feedback_enabled: false });
});

test("a member tells how a booking went and the admin handles it", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room, member } = await createBookableRoom(api, suffix);
	// Only bookings that end after the switch-on are asked about
	await api.put(SETTINGS, { reservation_feedback_enabled: true });
	const end = new Date(Date.now() + 2_000);
	const title = `Club night ${suffix}`;
	await api.post("/reservations", {
		user_id: member.id,
		title,
		status: "confirmed",
		occurrences: [
			{
				resource_id: room.id,
				start_time: new Date(end.getTime() - 3600_000).toISOString(),
				end_time: end.toISOString(),
			},
		],
	});

	// The e2e server runs the scheduler every two seconds
	const memberPage = await signedInPage(browser, member.email);
	const card = memberPage.getByRole("region", {
		name: `How did your booking ${title} go?`,
	});
	await expect(async () => {
		await memberPage.reload();
		await expect(card).toBeVisible({ timeout: 2_000 });
	}).toPass({ timeout: 30_000 });

	await card.getByRole("radio", { name: "2" }).click();
	await card.getByLabel("How many people attended?").fill("12");
	await card
		.getByRole("group", { name: "Did anything break?" })
		.getByText("Yes")
		.click();
	const damage = `A chair broke ${suffix}`;
	await card.getByLabel("What broke?").fill(damage);
	await card.getByRole("button", { name: "Send answer" }).click();
	await expect(
		card.getByText("The administrators can see the problems you reported."),
	).toBeVisible();

	// Answered: not asked again
	await memberPage.reload();
	await expect(memberPage.getByRole("heading", { name: "Home" })).toBeVisible();
	await expect(card).toHaveCount(0);

	// The answer is kept with the booking in My bookings → Past
	await memberPage.goto("/reservations?tab=past");
	await memberPage.getByRole("button", { name: "Show your answer" }).click();
	await expect(memberPage.getByText(damage)).toBeVisible();
	await expect(memberPage.getByText("12 attendees")).toBeVisible();

	// The admin sees it among the open answers and handles it
	await page.goto("/admin/feedback/reservations");
	await page.getByLabel("Search answers").fill(suffix);
	await expect(page.getByText(damage)).toBeVisible();
	await expect(page.getByText("Something broke")).toBeVisible();
	await expect(page.getByText("12 attendees")).toBeVisible();
	await page.getByRole("button", { name: "Mark handled" }).first().click();
	await expect(page.getByText(damage)).toHaveCount(0);
});
