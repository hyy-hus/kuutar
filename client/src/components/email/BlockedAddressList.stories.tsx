import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, fn, userEvent, within } from "storybook/test";
import { makeBlockedAddress } from "#/test/fixtures";
import { BlockedAddressList } from "./BlockedAddressList";

const meta = {
	title: "Components/Email/BlockedAddressList",
	component: BlockedAddressList,
	args: {
		onRemove: fn(),
		blocks: [
			makeBlockedAddress(),
			makeBlockedAddress({
				email: "aada.esimerkki@example.test",
				details:
					"550 5.1.1 The email account that you tried to reach does not exist",
				skipped: 1,
				user_id: "5b0e7f6a-1c2d-4e3f-8a9b-0c1d2e3f4a5b",
				user_name: "Aada Esimerkki",
				contact_reservations: 0,
			}),
		],
	},
} satisfies Meta<typeof BlockedAddressList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
	play: async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getAllByRole("listitem")).toHaveLength(2);
		await expect(canvas.getByText("Ei käyttäjätiliä")).toBeVisible();
		await expect(
			canvas.getByRole("link", { name: "Aada Esimerkki" }),
		).toBeVisible();
		await userEvent.click(
			canvas.getAllByRole("button", { name: "Poista esto" })[0],
		);
		await expect(args.onRemove).toHaveBeenCalledWith(
			"vanha.osoite@example.test",
		);
	},
};

export const Removing: Story = {
	args: { removing: "vanha.osoite@example.test" },
	play: async ({ canvasElement }) => {
		const [first] = within(canvasElement).getAllByRole("button", {
			name: "Poista esto",
		});
		await expect(first).toBeDisabled();
	},
};
