import { expect, test } from "./fixtures";
import {
	adminApi,
	createMember,
	occurrence,
	signedInPage,
	uniqueSuffix,
} from "./helpers";

const DAY = 24 * 60 * 60 * 1000;

test("slots held by an upcoming round are explained instead of failing on save", async ({
	browser,
	request,
}) => {
	const suffix = uniqueSuffix();
	const { post } = await adminApi(request);

	const group = await post("/groups", { name: `Hall users ${suffix}` });
	const collection = await post("/collections", { name: `Halls ${suffix}` });
	const hall = await post("/resources", {
		collection_id: collection.id,
		name: `Hall ${suffix}`,
		blocks_only: true,
	});
	const slot = async (title: string, days: number) => {
		const start = new Date(Date.now() + days * DAY);
		start.setMinutes(0, 0, 0);
		await post("/reservable-blocks", {
			title,
			occurrences: [occurrence(hall.id, start, 2)],
		});
	};
	await slot(`Free slot ${suffix}`, 2);
	await slot(`Round slot ${suffix}`, 12);
	await post("/rounds", {
		name: `Spring ${suffix}`,
		applications_open_at: new Date(Date.now() + DAY).toISOString(),
		applications_close_at: new Date(Date.now() + 3 * DAY).toISOString(),
		period_start: new Date(Date.now() + 10 * DAY).toISOString(),
		period_end: new Date(Date.now() + 20 * DAY).toISOString(),
		max_pending_per_resource: 2,
		resource_ids: [hall.id],
		group_ids: [group.id],
	});
	const { email } = await createMember({ post }, "Hall member", suffix, [
		group.id,
	]);
	const member = await signedInPage(browser, email);

	await member.goto("/reservations/create");
	await member.getByRole("button", { name: hall.name, exact: true }).click();

	// The round's slot is not offered; the notice says when to apply and what happens after
	await expect(
		member.getByText(`allocated in the booking round "Spring ${suffix}"`, {
			exact: false,
		}),
	).toBeVisible();
	await expect(member.getByText(/you can apply for them then/)).toBeVisible();
	await expect(
		member.getByText(/Slots still free after the round can be booked as usual/),
	).toBeVisible();
	await expect(member.getByText(`Free slot ${suffix}`)).toBeVisible();
	await expect(member.getByText(`Round slot ${suffix}`)).toHaveCount(0);
	await member.context().close();
});
