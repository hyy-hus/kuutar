import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, fn, userEvent, within } from "storybook/test";
import { SurveyCard } from "./SurveyCard";

const meta = {
	title: "Components/SurveyCard",
	component: SurveyCard,
	args: { onSubmit: fn(async () => {}), onDismiss: fn() },
} satisfies Meta<typeof SurveyCard>;
export default meta;
type Story = StoryObj<typeof meta>;

/** As it first appears on the home page: just the rating */
export const Compact: Story = {};

/** Picking a rating opens the optional text fields; sending thanks the user */
export const Answering: Story = {
	play: async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole("radio", { name: "4" }));
		await userEvent.type(
			canvas.getByLabelText("Palautetta (valinnainen)"),
			"Helppo käyttää",
		);
		await userEvent.click(
			canvas.getByRole("button", { name: "Lähetä vastaus" }),
		);
		await expect(args.onSubmit).toHaveBeenCalledWith({
			rating: 4,
			feedback: "Helppo käyttää",
			suggestions: null,
		});
		await expect(
			await canvas.findByText("Kiitos palautteestasi!"),
		).toBeVisible();
	},
};
