import type { Meta, StoryObj } from "@storybook/tanstack-react";
import type { ReservationWithOccurrences } from "#/hooks/useReservations";
import { makeReservation, resetFixtures } from "#/test/fixtures";
import { ReservationTable } from "./AdminReservationTable";

resetFixtures();

const at = (day: number, hour: number) =>
	new Date(Date.UTC(2026, 11, day, hour, 0)).toISOString();

function row(
	title: string,
	day: number,
	hour: number,
	extra: Partial<ReservationWithOccurrences> = {},
): ReservationWithOccurrences {
	const reservation = makeReservation({ title, ...extra });
	return {
		...reservation,
		occurrences: [
			{
				id: `${title}-${day}`,
				reservation_id: reservation.id,
				resource_id: "r1",
				start_time: at(day, hour),
				end_time: at(day, hour + 2),
				created_at: at(1, 8),
			},
		],
	} as ReservationWithOccurrences;
}

const meta = {
	title: "Components/AdminReservationTable",
	component: ReservationTable,
	decorators: [
		(Story) => (
			<div className="@container rounded-md border-2 border-line-strong bg-surface-raised">
				<Story />
			</div>
		),
	],
	args: {
		rows: [
			row("Hallituksen kokous", 7, 15, {
				contract_printed_at: at(3, 9),
			}),
			row("Sitsit", 7, 17),
			row("Elokuvailta", 9, 16, { contract_printed_at: at(3, 9) }),
		],
		resourceMap: new Map([["r1", "Kristallisali"]]),
		onStatusChange: () => {},
		onMarkPrinted: async () => {},
		isUpdating: false,
		conflictSource: null,
		onConflictSourceChange: () => {},
		selectable: false,
		groupByDay: true,
	},
} satisfies Meta<typeof ReservationTable>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The schedule: confirmed reservations by day, some contracts printed already */
export const Schedule: Story = {};

/** The approval queue: pending requests with approve and reject actions */
export const PendingQueue: Story = {
	args: {
		rows: [
			row("Vuosijuhla", 7, 17, { status: "pending" }),
			row("Workshop", 8, 10, { status: "pending" }),
		],
	},
};
