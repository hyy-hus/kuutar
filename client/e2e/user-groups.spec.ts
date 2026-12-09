import { expect, test } from "./fixtures";
import { adminApi, createMember, signedInPage, uniqueSuffix } from "./helpers";

test("a second group gives a user that group's rooms", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const { post } = await adminApi(request);

	const choir = await post("/groups", { name: `Choir ${suffix}` });
	const band = await post("/groups", { name: `Band ${suffix}` });
	const collection = await post("/collections", { name: `Groups ${suffix}` });
	const room = await post("/resources", {
		collection_id: collection.id,
		name: `Band room ${suffix}`,
		is_public: false,
		reservation_restricted: true,
		visibility_group_ids: [band.id],
		group_ids: [band.id],
	});
	const user = await createMember({ post }, "Singer", suffix, [choir.id]);

	// The admin adds the band as a second group
	await page.goto(`/admin/users/edit/${user.id}`);
	await expect(page.getByLabel(`Choir ${suffix}`)).toBeChecked();
	await page.getByLabel(`Band ${suffix}`).check();
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page).toHaveURL(new RegExp(`/admin/users/${user.id}$`));
	await expect(page.getByText(`Band ${suffix}`, { exact: true })).toBeVisible();
	await expect(page.getByText(`Choir ${suffix}`, { exact: true })).toBeVisible();

	// The user now sees the band's room
	const singer = await signedInPage(browser, user.email);
	await singer.goto("/reservations/create");
	await expect(
		singer.getByRole("button", { name: room.name, exact: true }),
	).toBeVisible();
	await singer.context().close();
});
