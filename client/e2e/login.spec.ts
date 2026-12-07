import { expect, test } from "./fixtures";

test.use({ storageState: { cookies: [], origins: [] } });

test("signs in with a password and stays signed in after a reload", async ({
	page,
}) => {
	await page.goto("/");
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	// The dialog opens on the email-code form; switch to password sign-in
	await page.getByRole("button", { name: "Sign in with password" }).click();
	await page.getByLabel("Email").fill("admin@localhost");
	await page.getByLabel("Password").fill("Admin");
	await page.getByRole("button", { name: "Sign in", exact: true }).click();
	const account = page.getByRole("button", { name: "User account" });
	await expect(account).toBeVisible();

	// Only the refresh token is kept; the access token lives in memory
	const keys = await page.evaluate(() => Object.keys(localStorage));
	expect(keys).toContain("refresh_token");
	expect(keys).not.toContain("access_token");

	// A reload gets a new access token with the refresh token
	await page.reload();
	await expect(account).toBeVisible();
});
