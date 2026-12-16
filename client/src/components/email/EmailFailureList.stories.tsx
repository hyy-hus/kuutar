import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, within } from "storybook/test";
import { makeFailedEmail } from "#/test/fixtures";
import { EmailFailureList } from "./EmailFailureList";

const meta = {
	title: "Components/Email/EmailFailureList",
	component: EmailFailureList,
	args: {
		failures: [
			makeFailedEmail(),
			makeFailedEmail({
				kind: "sign_in_code",
				recipient: "aino.esimerkki@example.test",
				role: "to",
				subject: "Kirjautumiskoodisi - Varauskalenteri",
				details: "550 5.7.1 Message rejected as spam",
				reservation_id: null,
			}),
		],
	},
} satisfies Meta<typeof EmailFailureList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getAllByRole("listitem")).toHaveLength(2);
		await expect(canvas.getByText(/No such user/)).toBeVisible();
		await expect(
			canvas.getAllByRole("link", { name: "Avaa varaus" }),
		).toHaveLength(1);
	},
};
