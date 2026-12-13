import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, fn, userEvent, within } from "storybook/test";
import { BugReportDialog } from "./BugReportDialog";

const meta = {
	title: "Components/BugReportDialog",
	component: BugReportDialog,
	args: {
		open: true,
		onOpenChange: fn(),
		email: "maija@example.test",
		onSubmit: fn(async () => {}),
		context: {
			href: "/reservations/create?resource=sauna",
			previousHref: "/calendar",
			title: "Kuutar",
			locale: "fi",
			theme: "light",
			viewport: "1440x900",
			pixelRatio: 2,
			online: true,
			clientVersion: "0.9.0",
			clientCommit: "06b6119",
			serverVersion: "0.9.0",
			recentErrors: [
				{
					kind: "api",
					method: "POST",
					path: "/reservations",
					status: 500,
					at: "2026-12-13T10:00:00.000Z",
				},
			],
		},
	},
} satisfies Meta<typeof BugReportDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A signed-in user: the reply address is filled in from their account */
export const SignedIn: Story = {
	play: async ({ args, canvasElement }) => {
		// The dialog renders in a portal, outside the story's canvas
		const body = within(canvasElement.ownerDocument.body);
		await userEvent.type(
			body.getByLabelText(/Mitä tapahtui/),
			"Tallennus ei onnistu",
		);
		await userEvent.click(body.getByLabelText("Haluan vastauksen"));
		await expect(
			body.getByLabelText(/Sähköposti vastausta varten/),
		).toHaveValue("maija@example.test");
		await userEvent.click(
			body.getByRole("button", { name: "Lähetä ilmoitus" }),
		);
		await expect(args.onSubmit).toHaveBeenCalled();
		await expect(await body.findByText(/Kiitos ilmoituksesta/)).toBeVisible();
	},
};

/** A guest types their own address if they want a reply */
export const Guest: Story = {
	args: { email: null },
};
