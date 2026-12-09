import { useMemo } from "react";
import {
	type DaySegment,
	type EventGrouping,
	layoutDay,
} from "#/utils/calendarUtils";
import { ReservationBlock } from "./ReservationBlock";

interface DayColumnProps {
	events: DaySegment[];
	columnIndex: number;
	/** Height of one hour row in rem */
	hourHeightRem: number;
	/** Keeps overlapping events of the same resource or booker side by side */
	grouping?: EventGrouping;
}

export function DayColumn({
	events,
	columnIndex,
	hourHeightRem,
	grouping,
}: DayColumnProps) {
	const placed = useMemo(() => layoutDay(events, grouping), [events, grouping]);

	return (
		<div
			className="relative w-full h-full pointer-events-none"
			style={{
				gridColumn: columnIndex,
				gridRow: "2 / -1", // Align cleanly to the start of 00:00 below the header
			}}
		>
			{placed.map((evt) => (
				<ReservationBlock
					key={evt.id}
					event={evt}
					hourHeightRem={hourHeightRem}
				/>
			))}
		</div>
	);
}
