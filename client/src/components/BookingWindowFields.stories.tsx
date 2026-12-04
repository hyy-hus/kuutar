import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { useState } from "react";
import type { WindowRule } from "#/utils/bookingWindow";
import { BookingWindowFields, WindowSummary } from "./BookingWindowFields";

const meta = {
	title: "Components/BookingWindowFields",
	component: BookingWindowFields,
	args: { value: { type: "none" }, onChange: () => {} },
} satisfies Meta<typeof BookingWindowFields>;
export default meta;
type Story = StoryObj<typeof meta>;

function Editable({
	initial,
	allowDefault,
}: {
	initial: WindowRule;
	allowDefault?: boolean;
}) {
	const [rule, setRule] = useState(initial);
	return (
		<BookingWindowFields
			value={rule}
			onChange={setRule}
			allowDefault={allowDefault}
			defaultSummary="Seuraa varausasetusten oletusta."
		/>
	);
}

/** The system-wide default on the settings page */
export const Steps: Story = {
	render: () => (
		<Editable
			initial={{ type: "steps", months: 2, open_day: 1, open_time: "09:00:00" }}
		/>
	),
};

/** A resource that keeps the default unless the admin picks its own window */
export const ResourceDefault: Story = {
	render: () => <Editable initial={{ type: "default" }} allowDefault />,
};

/** A fixed last date, e.g. before the resource is retired */
export const Until: Story = {
	render: () => <Editable initial={{ type: "until", date: "2027-07-31" }} />,
};

/** Where a saved stepped window stands now */
export const Summary: Story = {
	render: () => (
		<WindowSummary
			state={{
				reservable_before: "2027-01-31T22:00:00Z",
				next_opens_at: "2027-01-01T07:00:00Z",
				next_reservable_before: "2027-02-28T22:00:00Z",
			}}
		/>
	),
};
