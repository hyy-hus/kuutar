// src/components/calendar/TimeGrid.tsx

import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	type DaySegment,
	type EventGrouping,
	todayColumnIndex,
} from "#/utils/calendarUtils";
import { cn } from "#/utils/cn";
import { formatDateTimeLocal, useDateFormatter } from "#/utils/date";
import { DayColumn } from "./DayColumn";

/** One sample timestamp per hour of the day, for the locale-formatted hour labels */
const hourDates = Array.from(
	{ length: 24 },
	(_, i) => new Date(2000, 0, 1, i, 0, 0, 0),
);

/** One column of the hour grid: a day (days view) or a resource's lane (resources view) */
export interface TimeGridColumn {
	key: string;
	header: ReactNode;
	/** The day the column shows */
	date: Date;
	events: DaySegment[];
	/** Accessible name of the hour cell starting at `start` */
	slotLabel: (start: Date) => string;
	/** Books the picked hour; without it the column's cells are not bookable */
	onSlot?: (startTimeISO: string, endTimeISO: string) => void;
}

interface TimeGridProps {
	columns: TimeGridColumn[];
	/** Height of one hour row in rem */
	hourHeightRem: number;
	/** Narrowest a column may get before the grid scrolls sideways */
	minColumnWidth: string;
	grouping?: EventGrouping;
}

/** Current time, refreshed every minute */
function useNow(): Date {
	const [now, setNow] = useState(() => new Date());
	useEffect(() => {
		const timer = setInterval(() => setNow(new Date()), 60000);
		return () => clearInterval(timer);
	}, []);
	return now;
}

/** Line at the current time, drawn inside today's columns only */
function NowLine({ now }: { now: Date }) {
	const minutes = now.getHours() * 60 + now.getMinutes();
	return (
		<div
			data-testid="now-line"
			aria-hidden="true"
			className="absolute left-0 right-0 z-10 flex items-center pointer-events-none"
			style={{ top: `${(minutes / 1440) * 100}%` }}
		>
			<span className="-ml-1 size-2 shrink-0 rounded-full bg-purple-700 dark:bg-purple-400" />
			<span className="h-0.5 flex-1 bg-purple-700 dark:bg-purple-400" />
		</div>
	);
}

/**
 * The 24-hour grid shared by the days view and the resources view: a sticky header row and
 * hour column, hour cells that book on double-click or Enter, and the events drawn over them.
 */
export function TimeGrid({
	columns,
	hourHeightRem,
	minColumnWidth,
	grouping,
}: TimeGridProps) {
	const { t } = useTranslation();
	const { formatTime } = useDateFormatter();
	const now = useNow();
	const hours = hourDates.map((d) => formatTime(d));
	const scrollRef = useRef<HTMLDivElement>(null);
	const [hoveredCell, setHoveredCell] = useState<{
		row: number;
		col: number;
	} | null>(null);

	const prevHourHeightRef = useRef<number | null>(null);

	useEffect(() => {
		const scroller = scrollRef.current;
		if (!scroller) return;
		const prevHourHeight = prevHourHeightRef.current;
		prevHourHeightRef.current = hourHeightRem;

		if (prevHourHeight === null) {
			// Start with the previous hour at the top, so the current hour is in view with some context.
			// The sticky 3rem header covers the area above the hour rows.
			const remPx = Number.parseFloat(
				getComputedStyle(document.documentElement).fontSize,
			);
			const firstHour = Math.max(0, new Date().getHours() - 1);
			scroller.scrollTop = firstHour * hourHeightRem * remPx;
		} else if (prevHourHeight !== hourHeightRem) {
			// Keep the same hour at the top when the row height changes
			scroller.scrollTop *= hourHeightRem / prevHourHeight;
		}
	}, [hourHeightRem]);

	/** Start of the hour a cell stands for (hour rows count from 1) */
	const cellStart = (row: number, column: TimeGridColumn) => {
		const date = new Date(column.date);
		date.setHours(row - 1, 0, 0, 0);
		return date;
	};

	const bookCell = (row: number, column: TimeGridColumn) => {
		if (!column.onSlot) return;
		const start = cellStart(row, column);
		const end = new Date(start);
		end.setHours(row, 0, 0, 0);
		column.onSlot(formatDateTimeLocal(start), formatDateTimeLocal(end));
	};

	const count = columns.length;

	return (
		<div
			ref={scrollRef}
			className="flex-1 min-h-0 overflow-auto border border-stone-200 dark:border-stone-800 rounded-md bg-stone-50 dark:bg-stone-950"
		>
			<div
				className="relative grid divide-x divide-y divide-stone-200 dark:divide-stone-800 min-w-full"
				style={{
					gridTemplateRows: `3rem repeat(24, ${hourHeightRem}rem)`,
					gridTemplateColumns: `3.5rem repeat(${count}, minmax(${count === 1 ? "100%" : minColumnWidth}, 1fr))`,
				}}
			>
				{/* Corner and header row */}
				<div
					className="sticky top-0 left-0 z-40 bg-stone-100 dark:bg-stone-900 border-b border-r border-stone-300 dark:border-stone-700"
					style={{ gridRow: 1, gridColumn: 1 }}
				/>
				{columns.map((column, i) => (
					<div
						key={`head-${column.key}`}
						className="sticky top-0 z-30 flex min-w-0 flex-col items-center justify-center p-1 text-xs font-semibold select-none bg-stone-100 dark:bg-stone-900 border-b border-stone-300 dark:border-stone-700"
						style={{ gridRow: 1, gridColumn: i + 2 }}
					>
						{column.header}
					</div>
				))}

				{/* Hour column */}
				{hours.map((hour, h) => (
					<div
						key={`hour-${hour}`}
						className="sticky left-0 z-25 flex items-center justify-center p-1 text-xs tabular-nums select-none bg-stone-100 dark:bg-stone-900 border-r border-stone-300 dark:border-stone-700 text-stone-600 dark:text-stone-400"
						style={{ gridRow: h + 2, gridColumn: 1 }}
					>
						{hour}
					</div>
				))}

				{/* Hour cells */}
				{columns.map((column, i) =>
					hours.map((hour, h) => {
						const row = h + 1;
						const col = i + 1;
						const style = { gridRow: row + 1, gridColumn: col + 1 };
						const cellKey = `cell-${column.key}-${row}`;

						if (!column.onSlot) {
							return (
								<div
									key={cellKey}
									aria-hidden="true"
									className="bg-[repeating-linear-gradient(135deg,transparent_0_6px,var(--color-stone-200)_6px_7px)] dark:bg-[repeating-linear-gradient(135deg,transparent_0_6px,var(--color-stone-800)_6px_7px)]"
									style={style}
								/>
							);
						}

						const isHovered =
							hoveredCell?.row === row && hoveredCell?.col === col;
						return (
							<button
								key={cellKey}
								type="button"
								aria-label={column.slotLabel(cellStart(row, column))}
								onDoubleClick={() => bookCell(row, column)}
								onKeyDown={(e) => {
									if (e.key === "Enter" || e.key === " ") {
										e.preventDefault();
										bookCell(row, column);
									}
								}}
								onMouseEnter={() => setHoveredCell({ row, col })}
								onMouseLeave={() => setHoveredCell(null)}
								className={cn(
									"transition-colors flex flex-col justify-between items-center p-1 text-xs select-none cursor-pointer",
									isHovered
										? "bg-purple-100/70 dark:bg-purple-950/40 border-purple-300 dark:border-purple-800"
										: "bg-stone-50 dark:bg-stone-900/40 hover:bg-stone-100 dark:hover:bg-stone-900",
								)}
								style={style}
							>
								{isHovered && (
									<span className="w-full text-center text-xs tabular-nums text-purple-800 dark:text-purple-300 bg-purple-200/60 dark:bg-purple-900/60 rounded px-1 py-0.5 mt-auto">
										{hour} {t("kaksoisklikkaa", "(Kaksoisklikkaa)")}
									</span>
								)}
							</button>
						);
					}),
				)}

				{/* Events over each column */}
				{columns.map((column, i) => (
					<div
						key={`events-${column.key}`}
						className="pointer-events-none relative"
						style={{ gridColumn: i + 2, gridRow: "2 / span 24" }}
					>
						<DayColumn
							events={column.events}
							columnIndex={i + 2}
							hourHeightRem={hourHeightRem}
							grouping={grouping}
						/>
						{todayColumnIndex(column.date, 1, now) === 0 && (
							<NowLine now={now} />
						)}
					</div>
				))}
			</div>
		</div>
	);
}
