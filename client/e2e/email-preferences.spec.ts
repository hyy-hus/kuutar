import { expect, test } from "./fixtures";
import {
	ADMIN,
	adminApi,
	createMember,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member turns optional emails off and the choice sticks", async ({
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const api = await adminApi(request);
	const member = await createMember(api, "Pref Member", suffix, []);

	const page = await signedInPage(browser, member.email);
	await page.goto("/me");
	const reminders = page.getByRole("checkbox", { name: /^Reminders/ });
	const copies = page.getByRole("checkbox", {
		name: /^Copies as contact person/,
	});
	await expect(reminders).toBeChecked();
	await expect(copies).toBeChecked();

	await reminders.uncheck();
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page.getByText("Changes saved.")).toBeVisible();

	await page.reload();
	await expect(reminders).not.toBeChecked();
	await expect(copies).toBeChecked();
	await expect(
		page.getByRole("checkbox", { name: /^Feedback requests/ }),
	).toBeChecked();

	// Admins see it on the user page
	const admin = await signedInPage(browser, ADMIN.email, ADMIN.password);
	await admin.goto(`/admin/users/${member.id}`);
	await expect(admin.getByText("Turned off")).toBeVisible();
	await expect(admin.getByRole("definition").filter({ hasText: /^Reminders$/ })).toBeVisible();
});
