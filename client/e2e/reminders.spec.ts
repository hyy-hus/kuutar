import { expect, test } from "./fixtures";
import { adminApi } from "./helpers";

test("admin switches reminder emails on and turns them off for one resource", async ({
	page,
	request,
}) => {
	const api = await adminApi(request);
	const suffix = `${Date.now()}-${Math.floor(Math.random() * 1000)}`;
	const collection = await api.post("/collections", {
		name: `Reminders ${suffix}`,
	});
	const room = await api.post("/resources", {
		collection_id: collection.id,
		name: `Reminder room ${suffix}`,
	});

	try {
		await page.goto("/admin/settings");
		const send = page.getByLabel("Send reminders");
		await expect(send).not.toBeChecked();
		await send.check();
		await page.getByRole("button", { name: "Save changes" }).click();
		await expect(page.getByText("Settings saved.")).toBeVisible();

		// The resource follows the default, which is now on; override it
		await page.goto(`/resources/edit/${room.id}`);
		const reminders = page.getByLabel("Reminder emails");
		await expect(reminders).toHaveValue("default");
		await expect(
			reminders.getByRole("option", { name: "Default (on)" }),
		).toBeAttached();
		await reminders.selectOption("off");
		await page.getByRole("button", { name: "Save changes" }).click();
		await expect(page).toHaveURL(new RegExp(`/resources/${room.id}$`));

		await page.goto(`/resources/edit/${room.id}`);
		await expect(page.getByLabel("Reminder emails")).toHaveValue("off");
	} finally {
		// Other tests expect reminders off
		await api.put("/settings/booking", { reminders_enabled: false });
	}
});
