import { expect, test } from "./fixtures";
import {
	adminApi,
	authHeaders,
	createMember,
	MEMBER_PASSWORD,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

test("a moderator approves requests for their resource only", async ({
	page,
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const { post } = await adminApi(request);

	const group = await post("/groups", { name: `Mod group ${suffix}` });
	const collection = await post("/collections", { name: `Mod ${suffix}` });
	const room = await post("/resources", {
		collection_id: collection.id,
		name: `Mod room ${suffix}`,
	});
	const other = await post("/resources", {
		collection_id: collection.id,
		name: `Other room ${suffix}`,
	});
	const moderator = await createMember({ post }, "Moderator", suffix, [group.id]);
	const requester = await createMember({ post }, "Requester", suffix, [group.id]);

	// The requester asks for both rooms
	const asRequester = await authHeaders(request, requester.email, MEMBER_PASSWORD);
	const ask = (resourceId: string, title: string) => {
		const start = new Date(Date.now() + 5 * 24 * 3600_000);
		return post(
			"/reservations",
			{ title, occurrences: [occurrence(resourceId, start)] },
			asRequester,
		);
	};
	await ask(room.id, `Party ${suffix}`);
	await ask(other.id, `Elsewhere ${suffix}`);

	// The admin makes the moderator moderate the first room in the resource form
	await page.goto(`/resources/edit/${room.id}`);
	await page.getByRole("searchbox", { name: "Search users" }).fill(suffix);
	await page.getByLabel(`Moderator ${suffix} (${moderator.email})`).check();
	await page.getByRole("button", { name: "Save changes" }).click();
	await expect(page).toHaveURL(new RegExp(`/resources/${room.id}$`));

	// The moderator sees the staff pages, and only their room's request
	const mod = await signedInPage(browser, moderator.email);
	await expect(mod.getByRole("link", { name: "Approvals" })).toBeVisible();
	await expect(mod.getByRole("link", { name: "Users" })).toHaveCount(0);
	await mod.getByRole("link", { name: "Approvals" }).click();
	const row = mod
		.getByRole("row")
		.filter({ has: mod.getByRole("link", { name: `Party ${suffix}` }) });
	await expect(row).toBeVisible();
	await expect(mod.getByRole("link", { name: `Elsewhere ${suffix}` })).toHaveCount(0);
	await row.getByRole("button", { name: "Approve" }).click();
	await expect(mod.getByRole("link", { name: `Party ${suffix}` })).toHaveCount(0);

	// Other admin pages stay closed
	await mod.goto("/admin/users");
	await expect(mod).toHaveURL(/\/$/);
	await mod.context().close();
});
