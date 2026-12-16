import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, fn, userEvent, within } from "storybook/test";
import { Button } from "#/components/Button";
import { AnonymizeDialog } from "./AnonymizeDialog";

const meta = {
	title: "Components/AnonymizeDialog",
	component: AnonymizeDialog,
	args: {
		email: "aino.esimerkki@example.test",
		name: "Aino Esimerkki",
		upcomingCount: 3,
		trigger: <Button variant="danger-outline">Anonymisoi henkilö</Button>,
		onConfirm: fn(async () => ({
			cancelled_bookings: 3,
			own_bookings_cleared: 12,
			other_bookings_cleared: 1,
			sessions_ended: 2,
			outlook_bookings: [],
		})),
	},
} satisfies Meta<typeof AnonymizeDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Confirm: Story = {
	play: async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole("button"));
		const dialog = within(canvasElement.ownerDocument.body);
		await expect(
			dialog.getByRole("button", { name: "Anonymisoi pysyvästi" }),
		).toBeDisabled();
	},
};

export const Done: Story = {
	play: async ({ canvasElement, args }) => {
		await userEvent.click(within(canvasElement).getByRole("button"));
		const dialog = within(canvasElement.ownerDocument.body);
		await userEvent.type(
			dialog.getByLabelText(/Kirjoita vahvistukseksi/),
			"aino.esimerkki@example.test",
		);
		await userEvent.click(
			dialog.getByRole("button", { name: "Anonymisoi pysyvästi" }),
		);
		await expect(args.onConfirm).toHaveBeenCalled();
		await expect(
			await dialog.findByText("Henkilö on anonymisoitu."),
		).toBeVisible();
	},
};
