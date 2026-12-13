import { expect, test } from "./fixtures";
import {
	adminApi,
	createMember,
	guestPage,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member reports a problem and an admin marks it handled", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const member = await createMember(api, "Reporter", suffix, []);
	const message = `Calendar shows the wrong week ${suffix}`;

	const memberPage = await signedInPage(browser, member.email);
	await memberPage.goto("/calendar");
	await memberPage.getByRole("button", { name: /User account/ }).click();
	await memberPage.getByRole("button", { name: "Report a problem" }).click();

	const dialog = memberPage.getByRole("dialog", { name: "Report a problem" });
	await dialog.getByLabel(/What happened/).fill(message);
	await dialog.getByLabel("I'd like a reply").check();
	await expect(dialog.getByLabel(/Email for the reply/)).toHaveValue(
		member.email,
	);
	await dialog.getByRole("button", { name: "Send report" }).click();
	await expect(
		dialog.getByText(`Thanks for the report! We will reply to ${member.email}.`),
	).toBeVisible();

	// The admin finds it among the open reports, with the page it was sent from
	await page.goto("/admin/feedback");
	await expect(page).toHaveURL(/\/admin\/feedback\/bugs$/);
	await page.getByLabel("Search reports").fill(suffix);
	await page.getByRole("link", { name: new RegExp(message) }).click();
	await expect(page.getByRole("heading", { name: "Bug report" })).toBeVisible();
	await expect(page.getByText(message)).toBeVisible();
	// The calendar adds its own search params to the URL
	await expect(page.getByText(/^\/calendar/)).toBeVisible();
	await expect(page.getByRole("link", { name: "Reply by email" })).toHaveAttribute(
		"href",
		`mailto:${member.email}`,
	);

	await page.getByLabel("Admin notes").fill("Fixed in the next release");
	await page.getByRole("button", { name: "Mark handled" }).click();
	await expect(page.getByText("Handled", { exact: true })).toBeVisible();
	await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();

	// It has left the open list
	await page.getByRole("link", { name: "Back to bug reports" }).click();
	await page.getByLabel("Search reports").fill(suffix);
	await expect(page.getByText("No results")).toBeVisible();
});

test("a guest can report a problem from the settings menu", async ({
	browser,
	page,
}) => {
	const suffix = uniqueSuffix();
	const guest = await guestPage(browser);
	await guest.goto("/");
	await guest.getByRole("button", { name: "Settings" }).click();
	// The footer has the same button; use the one in the opened menu
	await guest
		.getByRole("dialog")
		.getByRole("button", { name: "Report a problem" })
		.click();

	const dialog = guest.getByRole("dialog", { name: "Report a problem" });
	await dialog.getByLabel(/What happened/).fill(`Cannot sign in ${suffix}`);
	await dialog.getByLabel("I'd like a reply").check();
	await dialog.getByRole("button", { name: "Send report" }).click();
	await expect(dialog.getByText("Enter a valid email address.")).toBeVisible();
	await dialog
		.getByLabel(/Email for the reply/)
		.fill(`guest-${suffix}@example.com`);
	await dialog.getByRole("button", { name: "Send report" }).click();
	await expect(dialog.getByRole("status")).toBeVisible();

	await page.goto("/admin/feedback/bugs");
	await page.getByLabel("Search reports").fill(suffix);
	await expect(
		page.getByRole("link", { name: new RegExp(`Cannot sign in ${suffix}`) }),
	).toContainText("Guest");
});
