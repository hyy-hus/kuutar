import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	daysFromNow,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

const SETTINGS = "/feedback/settings";

// The survey setting is global; switch it off again so other tests never see the card
test.afterEach(async ({ request }) => {
	const api = await adminApi(request);
	await api.put(SETTINGS, {
		survey_enabled: false,
		survey_spread_days: 30,
		survey_cooldown_days: 90,
	});
});

test("a member who has booked answers the survey and the admin reads it", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room, member } = await createBookableRoom(api, suffix);
	// A booking that has already happened makes the member someone worth asking
	await api.post("/reservations", {
		user_id: member.id,
		title: `Past booking ${suffix}`,
		status: "confirmed",
		occurrences: [occurrence(room.id, daysFromNow(-2, 10))],
	});

	// Off by default: no card
	const memberPage = await signedInPage(browser, member.email);
	const card = memberPage.getByRole("region", {
		name: "What do you think of the booking system?",
	});
	await expect(memberPage.getByRole("heading", { name: "Home" })).toBeVisible();
	await expect(card).toHaveCount(0);

	// The admin switches it on for everyone at once (no spread, so the test needn't wait)
	await page.goto("/admin/feedback/surveys");
	await page.getByText("Survey settings").click();
	await page.getByLabel(/Ask users/).check();
	await page.getByLabel("Spread the first prompts over (days)").fill("0");
	await page.getByRole("button", { name: "Save" }).click();
	await expect(page.getByText("Saved.")).toBeVisible();

	await memberPage.reload();
	await card.getByRole("radio", { name: "4" }).click();
	const feedback = `Booking was easy ${suffix}`;
	await card.getByLabel("Feedback (optional)").fill(feedback);
	await card.getByRole("button", { name: "Send answer" }).click();
	await expect(card.getByText("Thanks for your feedback!")).toBeVisible();

	// Not asked again
	await memberPage.reload();
	await expect(memberPage.getByRole("heading", { name: "Home" })).toBeVisible();
	await expect(card).toHaveCount(0);

	// The admin sees it as unread and marks it read
	await page.reload();
	await page.getByLabel("Search answers").fill(suffix);
	await expect(page.getByText(feedback)).toBeVisible();
	await expect(page.getByText("Rating 4")).toBeVisible();
	await page.getByRole("button", { name: "Mark read" }).click();
	await expect(page.getByText(feedback)).toHaveCount(0);
});
