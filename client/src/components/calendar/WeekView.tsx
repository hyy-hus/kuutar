// src/components/calendar/WeekView.tsx

import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import {
	type CalendarEvent,
	type EventGrouping,
	splitEventsByDay,
	todayColumnIndex,
} from "#/utils/calendarUtils";
import { addDays, useDateFormatter } from "#/utils/date";
import { TimeGrid, type TimeGridColumn } from "./TimeGrid";

interface WeekViewProps {
	start: Date;
	days: number;
	/** Height of one hour row in rem */
	hourHeightRem: number;
	events: CalendarEvent[];
	/** Keeps overlapping events of the same resource or booker side by side */
	grouping?: EventGrouping;
	onSlotDoubleClick?: (startTimeISO: string, endTimeISO: string) => void;
}

/** Day columns side by side on the hour grid */
export function WeekView({
	start,
	days,
	hourHeightRem,
	events,
	grouping,
	onSlotDoubleClick,
}: WeekViewProps) {
	const { t } = useTranslation();
	const { formatDate, formatWeekdayShort, formatDayMonth } = useDateFormatter();
	const todayColumn = todayColumnIndex(start, days, new Date());

	const eventsByDay = useMemo(
		() => splitEventsByDay(events, start, days),
		[events, start, days],
	);

	const columns: TimeGridColumn[] = eventsByDay.map((dayEvents, i) => {
		const date = addDays(start, i);
		// Same short weekday as the month view's column headers
		const weekday = formatWeekdayShort(date);
		const isToday = i === todayColumn;
		return {
			key: `day-${i}`,
			date,
			events: dayEvents,
			header: (
				<>
					<span
						className={`font-semibold text-xs truncate ${isToday ? "text-purple-700 dark:text-purple-400" : ""}`}
					>
						{weekday.charAt(0).toUpperCase() + weekday.slice(1)}
					</span>
					<span className="text-xs font-normal tabular-nums text-stone-600 dark:text-stone-400">
						{formatDayMonth(date)}
					</span>
				</>
			),
			slotLabel: (time) =>
				t("uusiVarausAjalle", "Uusi varaus: {{time}}", {
					time: formatDate(time),
				}),
			onSlot: (startISO, endISO) => onSlotDoubleClick?.(startISO, endISO),
		};
	});

	return (
		<TimeGrid
			columns={columns}
			hourHeightRem={hourHeightRem}
			minColumnWidth="11rem"
			grouping={grouping}
		/>
	);
}
