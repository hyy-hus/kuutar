import { expect, test } from "./fixtures";
import {
	adminApi,
	createMember,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a member checks their details when an admin asks for it (#35)", async ({
	page,
	browser,
	request,
}) => {
	const api = await adminApi(request);
	const suffix = uniqueSuffix();
	const group = await api.post("/groups", { name: `Group ${suffix}` });
	const member = await createMember(api, "Checker", suffix, [group.id]);
	expect(member.profile_reviewed_at).toBeTruthy();

	// The admin asks for a check on the user's page
	await page.goto(`/admin/users/${member.id}`);
	await page.getByRole("button", { name: "Ask to check details" }).click();
	await expect(page.getByText("Not checked")).toBeVisible();

	// Acting as the member, the admin is never stopped by the check
	page.once("dialog", (dialog) => dialog.accept());
	await page.getByRole("button", { name: "Act as user" }).click();
	await expect(page.getByText(/You are acting as/)).toBeVisible();
	await expect(
		page.getByRole("heading", { name: "Check your details" }),
	).toHaveCount(0);
	await page.getByRole("button", { name: "Back to your own account" }).click();

	// The member gets the check in place of the page they opened
	const memberPage = await signedInPage(browser, member.email);
	await memberPage.goto("/me");
	const check = memberPage.getByRole("heading", { name: "Check your details" });
	await expect(check).toBeVisible();
	await expect(memberPage.getByText(group.name)).toBeVisible();
	await memberPage.getByLabel("Phone number").fill("+358 40 555 0123");
	await memberPage.getByRole("button", { name: "Confirm details" }).click();

	// Confirming opens the page, and the check stays done after a reload
	await expect(check).toHaveCount(0);
	await expect(memberPage).toHaveURL(/\/me$/);
	await expect(memberPage.getByLabel("Phone number")).toHaveValue(
		"+358 40 555 0123",
	);
	await memberPage.reload();
	await expect(memberPage.getByLabel("Phone number")).toBeVisible();
	await expect(check).toHaveCount(0);

	// The admin sees today's check
	await page.goto(`/admin/users/${member.id}`);
	await expect(page.getByText("Not checked")).toHaveCount(0);
	await memberPage.context().close();
});
