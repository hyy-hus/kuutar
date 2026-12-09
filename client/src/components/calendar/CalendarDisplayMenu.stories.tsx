import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { CalendarDisplayMenu } from "./CalendarDisplayMenu";

const meta = {
	title: "Calendar/CalendarDisplayMenu",
	component: CalendarDisplayMenu,
	args: {
		hourHeight: 5,
		onHourHeightChange: () => {},
		groupBy: "resource",
		onGroupByChange: () => {},
		defaultOpen: true,
	},
} satisfies Meta<typeof CalendarDisplayMenu>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Days view: row height and the order of overlapping bookings */
export const DaysView: Story = {};
/** Resources view: one resource per lane, so only the row height */
export const ResourcesView: Story = {
	args: { groupBy: undefined, onGroupByChange: undefined },
};
