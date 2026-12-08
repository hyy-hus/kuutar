import type { Meta, StoryObj } from "@storybook/tanstack-react";
import type { HeatCell } from "#/hooks/useStats";
import { BusyHoursHeatmap, ResourceUsageList } from "./Charts";

/** Evenings busy on weekdays, afternoons at weekends; long bookings fill several hours */
function weekCells(): HeatCell[] {
	return Array.from({ length: 7 * 24 }, (_, i) => {
		const weekday = Math.floor(i / 24);
		const hour = i % 24;
		const weekend = weekday >= 5;
		const peak = weekend ? 14 : 18;
		const distance = Math.abs(hour - peak);
		const occupancy = hour < 8 ? 0 : Math.max(0, 0.6 - distance * 0.12);
		return { weekday, hour, occupancy, hours: occupancy * 12 };
	});
}

const meta = {
	title: "Stats/BusyHoursHeatmap",
	component: BusyHoursHeatmap,
	args: { cells: weekCells() },
} satisfies Meta<typeof BusyHoursHeatmap>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Empty: Story = {
	args: {
		cells: weekCells().map((c) => ({ ...c, hours: 0, occupancy: 0 })),
	},
};

export const ResourceUsage: StoryObj<typeof ResourceUsageList> = {
	render: (args) => <ResourceUsageList {...args} />,
	args: {
		data: [
			{
				resource_id: "r1",
				resource_name: "Kerhohuone",
				color: "sky",
				count: 42,
				hours: 120,
				occupancy: 0.17,
			},
			{
				resource_id: "r2",
				resource_name: "Sauna",
				count: 18,
				hours: 54,
				occupancy: 0.075,
			},
			{
				resource_id: "r3",
				resource_name: "Projektori",
				count: 0,
				hours: 0,
				occupancy: 0,
			},
		],
	},
};
