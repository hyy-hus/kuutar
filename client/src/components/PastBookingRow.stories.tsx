import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { fn } from "storybook/test";
import { PastBookingRow } from "./PastBookingRow";

const resources = [
	{ id: "00000000-0000-4000-8000-00000000000a", name: "Sauna" },
];
const base = {
	reservation_id: "00000000-0000-4000-8000-000000000002",
	title: "Saunailta",
	start_time: "2026-12-05T16:00:00Z",
	end_time: "2026-12-05T19:00:00Z",
	resources,
};

const meta = {
	title: "Components/PastBookingRow",
	component: PastBookingRow,
	decorators: [
		(Story) => (
			<ul className="divide-y divide-stone-200 rounded-md border-2 border-stone-800 bg-stone-50">
				<Story />
			</ul>
		),
	],
	args: {
		booking: { ...base, feedback: null },
		expanded: false,
		onToggle: fn(),
		onSubmit: fn(async () => {}),
	},
} satisfies Meta<typeof PastBookingRow>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Ended before feedback was asked: no feedback controls */
export const NotAsked: Story = {};

/** Waiting for feedback */
export const Open: Story = {
	args: {
		booking: {
			...base,
			feedback: { id: "00000000-0000-4000-8000-000000000001", state: "open" },
		},
	},
};

/** Answered, with the answer open */
export const Answered: Story = {
	args: {
		booking: {
			...base,
			feedback: {
				id: "00000000-0000-4000-8000-000000000001",
				state: "answered",
				rating: 3,
			},
		},
		expanded: true,
		request: {
			...base,
			id: "00000000-0000-4000-8000-000000000001",
			answered: true,
			dismissed: false,
			answer: {
				answered_at: "2026-12-06T08:00:00Z",
				rating: 3,
				attendee_count: 6,
				had_issues: true,
				issue_description: "Saunan kiuas ei lämmennyt kunnolla.",
				issue_resource_ids: [],
				had_damage: false,
			},
		},
	},
};
