import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { useQueryClient } from "@tanstack/react-query";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { expect, userEvent, within } from "storybook/test";
import { authKeys } from "#/hooks/useAuth";
import { makeMe } from "#/test/fixtures";
import { ProfileReview } from "./ProfileReview";

// Fictional groups only
const groups = [
	{ id: "g1", name: "Juhlatoimikunta" },
	{ id: "g2", name: "Henkilökunta" },
];

/** Signs the story in as `me` by putting it in the query cache */
function SignedIn({
	me,
	children,
}: {
	me: ReturnType<typeof makeMe>;
	children: ReactNode;
}) {
	const queryClient = useQueryClient();
	queryClient.setQueryData(authKeys.me(), me);
	return children;
}

const meta = {
	title: "Components/ProfileReview",
	component: ProfileReview,
	beforeEach({ msw }) {
		msw.use(
			http.get("*/groups", () => HttpResponse.json(groups)),
			http.patch("*/users/me", async ({ request }) =>
				HttpResponse.json({
					...makeMe(),
					...((await request.json()) as object),
					profile_review_due: false,
				}),
			),
		);
	},
} satisfies Meta<typeof ProfileReview>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A yearly check: the last one was over a year ago */
export const Overdue: Story = {
	render: () => (
		<SignedIn
			me={makeMe({
				group_ids: ["g1"],
				profile_reviewed_at: "2025-11-02T10:00:00Z",
				profile_review_due: true,
			})}
		>
			<ProfileReview />
		</SignedIn>
	),
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(
			canvas.getByText("Tarkistit tietosi viimeksi 2.11.2025."),
		).toBeVisible();
		await expect(await canvas.findByText("Juhlatoimikunta")).toBeVisible();
	},
};

/** The first check after the update, with no default contact details yet */
export const FirstCheck: Story = {
	render: () => (
		<SignedIn
			me={makeMe({
				profile_reviewed_at: null,
				profile_review_due: true,
				default_contact_person: null,
				default_contact_email: null,
				default_contact_phone: null,
			})}
		>
			<ProfileReview />
		</SignedIn>
	),
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.queryByText(/viimeksi/)).toBeNull();
		await userEvent.type(
			canvas.getByLabelText("Puhelinnumero"),
			"+358 40 555 0102",
		);
		await userEvent.click(
			canvas.getByRole("button", { name: "Vahvista tiedot" }),
		);
		await expect(await canvas.findByText("Tiedot tallennettu.")).toBeVisible();
	},
};

/** Emails to the address bounce: the user fixes or confirms it */
export const EmailNotWorking: Story = {
	render: () => (
		<SignedIn
			me={makeMe({
				email: "aino.vanha@example.test",
				email_problem: {
					reason: "mailbox_not_found",
					since: "2026-11-10T09:00:00Z",
				},
			})}
		>
			<ProfileReview />
		</SignedIn>
	),
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole("alert")).toHaveTextContent(
			"aino.vanha@example.test",
		);
	},
};
