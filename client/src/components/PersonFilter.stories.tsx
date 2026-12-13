import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { HttpResponse, http } from "msw";
import { expect, fn, userEvent, within } from "storybook/test";
import { PersonFilter } from "./PersonFilter";

const people = [
	{ id: "00000000-0000-4000-8000-000000000001", name: "Maija Meikäläinen" },
	{ id: "00000000-0000-4000-8000-000000000002", name: "Matti Mallikas" },
];

const meta = {
	title: "Components/PersonFilter",
	component: PersonFilter,
	args: { onChange: fn() },
	beforeEach({ msw }) {
		msw.use(
			http.get("*/people", ({ request }) => {
				const q = new URL(request.url).searchParams.get("q") ?? "";
				return HttpResponse.json(
					people.filter((p) => p.name.toLowerCase().includes(q.toLowerCase())),
				);
			}),
		);
	},
} satisfies Meta<typeof PersonFilter>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Idle: Story = {};

/** Typing a name lists the people found by the (mocked) API */
export const Searching: Story = {
	play: async ({ canvasElement, args }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole("button"));
		const body = within(document.body);
		await userEvent.type(body.getByRole("textbox"), "ma");
		await userEvent.click(await body.findByText("Matti Mallikas"));
		await expect(args.onChange).toHaveBeenCalledWith(people[1].id);
	},
};

/** A person chosen: a removable chip */
export const Chosen: Story = {
	args: { personId: people[0].id, personName: people[0].name },
};
