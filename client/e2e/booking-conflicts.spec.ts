import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	dateTimeLocal,
	daysFromNow,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

/**
 * A member's room with a confirmed booking tomorrow 10–11 and a restriction 14–16.
 * The member gets a browser of their own; the admin's `page` is not used.
 */
async function setUp(
	browser: Parameters<typeof signedInPage>[0],
	request: Parameters<typeof adminApi>[0],
) {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room, member } = await createBookableRoom(api, suffix);
	await api.post("/reservations", {
		title: `Existing booking ${suffix}`,
		status: "confirmed",
		occurrences: [occurrence(room.id, daysFromNow(1, 10))],
	});
	await api.post("/restrictions", {
		title: `Floor cleaning ${suffix}`,
		occurrences: [occurrence(room.id, daysFromNow(1, 14), 2)],
	});
	const memberPage = await signedInPage(browser, member.email);

	/** Opens the booking form for the room tomorrow from `hour`:30 for an hour */
	const openForm = async (hour: number) => {
		const start = daysFromNow(1, hour);
		start.setMinutes(30);
		const end = new Date(start.getTime() + 3600_000);
		const search = new URLSearchParams({
			start_time: dateTimeLocal(start),
			end_time: dateTimeLocal(end),
			resource_ids: room.id,
		});
		await memberPage.goto(`/reservations/create?${search}`);
	};
	return { memberPage, openForm };
}

const submit = (page: Page) =>
	page.getByRole("button", { name: "Create booking" });

test.describe("the booking form blocks a member's", () => {
	test("overlap with another booking", async ({ browser, request }) => {
		const { memberPage, openForm } = await setUp(browser, request);

		await openForm(10);
		await expect(memberPage.getByText("Overlapping bookings: 1")).toBeVisible();
		await expect(
			memberPage.getByText(/the selected time is already booked/),
		).toBeVisible();
		await expect(submit(memberPage)).toBeDisabled();

		// A free hour in between is fine
		await openForm(12);
		await expect(memberPage.getByText("No overlapping bookings.")).toBeVisible();
		await expect(memberPage.getByText(/Overlapping bookings/)).toHaveCount(0);
		await memberPage.context().close();
	});

	test("booking on a restricted period", async ({ browser, request }) => {
		const { memberPage, openForm } = await setUp(browser, request);

		await openForm(14);
		await expect(
			memberPage.getByText("The booking overlaps a restriction (1)"),
		).toBeVisible();
		await expect(
			memberPage.getByText(/the selected time is restricted/),
		).toBeVisible();
		await expect(submit(memberPage)).toBeDisabled();
		await memberPage.context().close();
	});
});
