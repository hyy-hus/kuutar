import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, fn, userEvent, within } from "storybook/test";
import { BookingFeedbackCard } from "./BookingFeedbackCard";

const meta = {
	title: "Components/BookingFeedbackCard",
	component: BookingFeedbackCard,
	args: {
		request: {
			id: "00000000-0000-4000-8000-000000000001",
			reservation_id: "00000000-0000-4000-8000-000000000002",
			title: "Lautapeli-ilta",
			start_time: "2026-12-12T16:00:00Z",
			end_time: "2026-12-12T19:00:00Z",
			resources: [
				{ id: "00000000-0000-4000-8000-00000000000a", name: "Kerhohuone" },
				{ id: "00000000-0000-4000-8000-00000000000b", name: "Keittiö" },
			],
			answered: false,
			dismissed: false,
		},
		onSubmit: fn(async () => {}),
		onDismiss: fn(),
	},
} satisfies Meta<typeof BookingFeedbackCard>;
export default meta;
type Story = StoryObj<typeof meta>;

/** As it first appears on the home page: the booking and a rating */
export const Compact: Story = {};

/** A yes opens the follow-up questions; sending thanks the booker */
export const ReportingAProblem: Story = {
	play: async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole("radio", { name: "3" }));
		const issues = canvas.getByRole("group", {
			name: "Oliko tilassa tai välineissä ongelmia?",
		});
		await userEvent.click(within(issues).getAllByRole("radio")[0]);
		await userEvent.click(canvas.getByRole("checkbox", { name: "Keittiö" }));
		await userEvent.type(
			canvas.getByLabelText("Mitä ongelmia?"),
			"Astianpesukone ei käynnistynyt",
		);
		await userEvent.click(
			canvas.getByRole("button", { name: "Lähetä vastaus" }),
		);
		await expect(args.onSubmit).toHaveBeenCalledWith(
			expect.objectContaining({
				rating: 3,
				had_issues: true,
				issue_resource_ids: ["00000000-0000-4000-8000-00000000000b"],
			}),
		);
		await expect(
			await canvas.findByText("Kiitos! Ylläpito näkee ilmoittamasi ongelmat."),
		).toBeVisible();
	},
};
