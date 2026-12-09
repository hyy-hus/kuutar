import type { Meta, StoryObj } from "@storybook/tanstack-react";
import type { CalendarEvent } from "#/utils/calendarUtils";
import { ResourceDayView } from "./ResourceDayView";

const resources = [
	{ id: "r1", name: "Kerhohuone", color: "violet" },
	{ id: "r2", name: "Sauna", color: "sky" },
	{ id: "r3", name: "Juhlasali", color: "emerald" },
	{ id: "r4", name: "Bändikämppä", color: "orange" },
	{ id: "r5", name: "Kamera", color: "pink" },
];

const at = (hour: number) =>
	new Date(2026, 10, 10, Math.floor(hour), (hour % 1) * 60);

function event(
	id: string,
	resourceId: string,
	from: number,
	to: number,
	over: Partial<CalendarEvent> = {},
): CalendarEvent {
	const resource = resources.find((r) => r.id === resourceId);
	return {
		id,
		reservationId: id,
		title: "Hallituksen kokous",
		start: at(from),
		end: at(to),
		resourceId,
		resourceName: resource?.name,
		resourceColor: resource?.color,
		userName: "Aino Virtanen",
		status: "confirmed",
		...over,
	};
}

const events: CalendarEvent[] = [
	event("a", "r1", 9, 11),
	event("b", "r1", 17, 20, { title: "Sitsit", status: "pending" }),
	event("c", "r2", 18, 21, { title: "Saunailta" }),
	event("d", "r3", 12, 16, { title: "Workshop" }),
	event("e", "r3", 14, 15, { title: "Kuoroharjoitus" }),
	{
		id: "block",
		blockId: "block",
		isBlock: true,
		title: "Iltavuoro",
		start: at(16),
		end: at(22),
		resourceId: "r4",
		resourceName: "Bändikämppä",
	},
	{
		id: "restr",
		restrictionId: "restr",
		isRestriction: true,
		title: "Siivous",
		start: at(7),
		end: at(8.5),
		resourceId: "r2",
	},
];

const meta = {
	title: "Calendar/ResourceDayView",
	component: ResourceDayView,
	parameters: { layout: "fullscreen" },
	decorators: [
		(Story) => (
			<div className="flex h-screen flex-col p-4">
				<Story />
			</div>
		),
	],
	args: {
		day: new Date(2026, 10, 10),
		resources,
		hourHeightRem: 3,
		events,
		// The band room takes only whole blocks
		canBook: (id: string) => id !== "r4",
		onSlot: () => {},
	},
} satisfies Meta<typeof ResourceDayView>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Lanes: Story = {};
export const Empty: Story = { args: { events: [] } };
