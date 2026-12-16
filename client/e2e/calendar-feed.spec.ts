import { readFile } from "node:fs/promises";
import { expect, test } from "./fixtures";
import {
	adminApi,
	createBookableRoom,
	daysFromNow,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member subscribes to their bookings and downloads one (#31)", async ({
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const { room, member } = await createBookableRoom(api, suffix);
	const title = `Choir ${suffix}`;
	const booking = await api.post("/reservations", {
		user_id: member.id,
		title,
		occurrences: [occurrence(room.id, daysFromNow(4, 18), 2)],
	});
	expect(booking.status).toBe("pending");

	// The member finds their feed link on their profile
	const page = await signedInPage(browser, member.email);
	await page.goto("/me");
	const field = page.getByLabel("Subscription link");
	await expect(field).toHaveValue(/\/calendar\/feeds\/.+\.ics$/);
	const feedUrl = await field.inputValue();

	const feed = async () => {
		const res = await request.get(feedUrl);
		expect(res.status()).toBe(200);
		expect(res.headers()["content-type"]).toContain("text/calendar");
		return (await res.text()).replaceAll("\r\n ", "");
	};
	let ics = await feed();
	expect(ics).toContain(`SUMMARY:${title} (pending)`);
	expect(ics).toContain("STATUS:TENTATIVE");
	expect(ics).toContain(`LOCATION:Room ${suffix}`);

	// Once approved, the booking is confirmed in the feed
	await api.send("patch", `/reservations/${booking.id}`, {
		status: "confirmed",
	});
	ics = await feed();
	expect(ics).toContain(`SUMMARY:${title}\r\n`);
	expect(ics).toContain("STATUS:CONFIRMED");

	// A new link replaces the old one
	page.once("dialog", (dialog) => dialog.accept());
	await page.getByRole("button", { name: "Create a new link" }).click();
	await expect(field).not.toHaveValue(feedUrl);
	expect((await request.get(feedUrl)).status()).toBe(404);
	expect((await request.get(await field.inputValue())).status()).toBe(200);

	// "Add to calendar" on the booking downloads it as an .ics file
	await page.goto(`/reservations/${booking.id}`);
	const download = page.waitForEvent("download");
	await page.getByRole("button", { name: "Add to calendar" }).click();
	const file = await download;
	expect(file.suggestedFilename()).toBe("varaus.ics");
	const text = await readFile(await file.path(), "utf8");
	expect(text).toContain("BEGIN:VEVENT");
	expect(text.replaceAll("\r\n ", "")).toContain(`SUMMARY:${title}`);

	await page.context().close();
});
