import { expect, test } from "./fixtures";
import {
	API_URL,
	adminApi,
	createMember,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("an admin follows what happened to an account in the audit log (#32)", async ({
	page,
	browser,
	request,
}) => {
	const api = await adminApi(request);
	const suffix = uniqueSuffix();
	const member = await createMember(api, "Audited", suffix, []);
	await api.send("patch", `/users/${member.id}`, {
		default_contact_phone: "+358 40 555 0177",
	});

	// One failed sign-in, then a successful one
	const failed = await request.post(`${API_URL}/auth/login`, {
		data: { email: member.email, password: "not-the-password" },
	});
	expect(failed.status()).toBe(401);
	const memberPage = await signedInPage(browser, member.email);
	await memberPage.close();

	// From the user's page to their events
	await page.goto(`/admin/users/${member.id}`);
	await page.getByRole("link", { name: "Show events" }).click();
	await expect(page).toHaveURL(new RegExp(`/admin/audit\\?.*person=${member.id}`));
	await expect(page.getByRole("heading", { name: "Audit log" })).toBeVisible();

	const rows = page.getByRole("listitem");
	await expect(rows.filter({ hasText: "Created a user" })).toHaveCount(1);
	await expect(rows.filter({ hasText: "Sign-in failed" })).toHaveCount(1);
	await expect(rows.filter({ has: page.getByText("Signed in", { exact: true }) })).toHaveCount(1);
	await expect(
		rows.filter({ hasText: "Viewed a user's details" }).first(),
	).toBeVisible();

	// The edit shows the field that changed, never its value
	const edit = rows.filter({ hasText: "Edited a user" });
	await edit.getByText("Edited a user").click();
	await expect(edit.getByText("default_contact_phone")).toBeVisible();
	await expect(page.getByText("555 0177")).toHaveCount(0);

	// Only failures
	await page.getByRole("button", { name: "Failed only" }).click();
	await expect(page).toHaveURL(/failed=true/);
	await expect(rows.filter({ hasText: "Sign-in failed" })).toHaveCount(1);
	await expect(rows.filter({ hasText: "Created a user" })).toHaveCount(0);
});
