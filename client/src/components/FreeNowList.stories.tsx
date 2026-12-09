import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { makeResource } from "#/test/fixtures";
import type { Availability } from "#/utils/resourceAvailability";
import { FreeNowList } from "./FreeNowList";

const now = new Date(2026, 10, 10, 13, 5);
const at = (h: number) => new Date(2026, 10, 10, h);

const resources = [
	makeResource({ id: "a", name: "Kerhohuone", color: "violet" }),
	makeResource({ id: "b", name: "Sauna", color: "sky" }),
	makeResource({ id: "c", name: "Juhlasali", color: "emerald" }),
	makeResource({
		id: "d",
		name: "Bändikämppä",
		color: "orange",
		blocks_only: true,
	}),
	makeResource({ id: "e", name: "Kamera", color: "pink" }),
];

const states: [string, Availability][] = [
	["a", { kind: "free", until: at(16) }],
	["b", { kind: "busy", until: at(15) }],
	["c", { kind: "free", until: null }],
	["d", { kind: "freeBlock", start: at(12), until: at(22) }],
	["e", { kind: "restricted", until: at(14) }],
];

const meta = {
	title: "Home/FreeNowList",
	component: FreeNowList,
	decorators: [
		(Story) => (
			<div className="max-w-sm">
				<Story />
			</div>
		),
	],
	args: { resources, availability: new Map(states), now },
} satisfies Meta<typeof FreeNowList>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Mixed: Story = {};
export const NothingFree: Story = {
	args: {
		availability: new Map(
			resources.map((r): [string, Availability] => [
				r.id,
				{ kind: "busy", until: at(15) },
			]),
		),
	},
};
