// src/components/calendar/ResourceDayView.tsx

import { Link } from "@tanstack/react-router";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { type CalendarEvent, laneEvents } from "#/utils/calendarUtils";
import { useDateFormatter } from "#/utils/date";
import { getResourceHex } from "#/utils/resourceColors";
import { TimeGrid, type TimeGridColumn } from "./TimeGrid";

export interface LaneResource {
	id: string;
	name: string;
	color?: string | null;
}

interface ResourceDayViewProps {
	day: Date;
	/** The lanes, in display order */
	resources: LaneResource[];
	/** Height of one hour row in rem */
	hourHeightRem: number;
	/** Per-resource events (`buildCalendarEvents` with `perResource`) */
	events: CalendarEvent[];
	/** Whether the user can book the resource at a freely picked hour */
	canBook: (resourceId: string) => boolean;
	onSlot: (
		resourceId: string,
		startTimeISO: string,
		endTimeISO: string,
	) => void;
}

/** One day with a column ("lane") per resource, shown even when nothing is booked there */
export function ResourceDayView({
	day,
	resources,
	hourHeightRem,
	events,
	canBook,
	onSlot,
}: ResourceDayViewProps) {
	const { t } = useTranslation();
	const { formatDate } = useDateFormatter();

	const lanes = useMemo(
		() =>
			laneEvents(
				events,
				resources.map((r) => r.id),
				day,
			),
		[events, resources, day],
	);

	const columns: TimeGridColumn[] = resources.map((resource) => {
		const bookable = canBook(resource.id);
		return {
			key: resource.id,
			date: day,
			events: lanes.get(resource.id) ?? [],
			header: (
				<Link
					to="/resources/$id"
					params={{ id: resource.id }}
					title={
						bookable
							? resource.name
							: `${resource.name} (${t("eiVapaastiVarattavissa", "Ei varattavissa vapaaseen aikaan")})`
					}
					className="focus-ring flex max-w-full min-w-0 items-center gap-1.5 rounded-sm px-1 hover:underline"
				>
					<span
						aria-hidden="true"
						className="size-2.5 shrink-0 rounded-full"
						style={{ backgroundColor: getResourceHex(resource.color) }}
					/>
					<span className="truncate">{resource.name}</span>
				</Link>
			),
			slotLabel: (time) =>
				t(
					"uusiVarausResurssilleAjalle",
					"Uusi varaus: {{resource}}, {{time}}",
					{
						resource: resource.name,
						time: formatDate(time),
					},
				),
			onSlot: bookable
				? (startISO, endISO) => onSlot(resource.id, startISO, endISO)
				: undefined,
		};
	});

	return (
		<TimeGrid
			columns={columns}
			hourHeightRem={hourHeightRem}
			minColumnWidth="9rem"
		/>
	);
}
