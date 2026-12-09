// src/utils/calendarUtils.ts

import type { components } from "#/api/schema";

export interface CalendarEvent {
	id: string;
	reservationId?: string;
	restrictionId?: string;
	isRestriction?: boolean;
	/** An available reservable block that can be clicked to reserve */
	isBlock?: boolean;
	blockId?: string;
	status?: string;
	title: string;
	userName?: string;
	start: Date;
	end: Date;
	resourceId: string;
	resourceName?: string;
	/** Palette key of the (first) resource, for coloring */
	resourceColor?: string;
}

/**
 * The part of an event that falls on a single calendar day. `start` and `end`
 * are clipped to the day; `eventStart` and `eventEnd` keep the full event times.
 */
export interface DaySegment extends CalendarEvent {
	eventStart: Date;
	eventEnd: Date;
	/** The event began on an earlier day */
	continuesBefore: boolean;
	/** The event goes on past midnight */
	continuesAfter: boolean;
}

export interface PlacedEvent extends DaySegment {
	/** 1-based column within the event's overlap cluster */
	col: number;
	/** Columns the event covers, widened into free columns to its right */
	span: number;
	/** Columns in the event's overlap cluster, which share the day column's width */
	cols: number;
}

/** How overlapping events are ordered side by side in the days view */
export type CalendarGroupBy = "time" | "resource" | "booker";

/**
 * Keeps events with the same key in adjacent columns. Keys are placed left to right
 * in `compare` order, so a key keeps its relative position through the day.
 */
export interface EventGrouping {
	key: (event: DaySegment) => string;
	compare: (a: string, b: string) => number;
}

/** Key for events that belong to no resource or booker (global restrictions, blocks), placed last */
const UNGROUPED_KEY = "\u0000ungrouped";

/**
 * Grouping for the days view: by resource (in `resourceOrder`, with a resource's free blocks
 * next to its bookings) or by booker (by name in `locale`). `time` keeps the plain layout.
 */
export function eventGrouping(
	groupBy: CalendarGroupBy,
	resourceOrder: string[],
	locale: string,
): EventGrouping | undefined {
	if (groupBy === "time") return undefined;

	const lastFirst =
		(compare: (a: string, b: string) => number) => (a: string, b: string) => {
			if (a === b) return 0;
			if (a === UNGROUPED_KEY) return 1;
			if (b === UNGROUPED_KEY) return -1;
			return compare(a, b);
		};

	if (groupBy === "resource") {
		const rank = new Map(resourceOrder.map((id, i) => [id, i]));
		const rankOf = (id: string) => rank.get(id) ?? resourceOrder.length;
		return {
			key: (e) => e.resourceId || UNGROUPED_KEY,
			compare: lastFirst((a, b) => rankOf(a) - rankOf(b) || (a < b ? -1 : 1)),
		};
	}

	const collator = new Intl.Collator(locale);
	return {
		key: (e) => {
			if (e.isRestriction || e.isBlock) return UNGROUPED_KEY;
			// Bookings without a known booker (e.g. synced from Outlook) stand alone
			return e.userName || `res:${e.reservationId ?? e.id}`;
		},
		compare: lastFirst((a, b) => {
			// Named bookers first, then the anonymous ones
			const aAnon = a.startsWith("res:");
			const bAnon = b.startsWith("res:");
			if (aAnon !== bAnon) return aAnon ? 1 : -1;
			return collator.compare(a, b) || (a < b ? -1 : 1);
		}),
	};
}

type Schemas = components["schemas"];

interface CalendarSources {
	reservations?: Schemas["ReservationWithOccurrences"][];
	restrictions?: Schemas["RestrictionWithOccurrences"][];
	blocks?: Schemas["ReservableBlockWithOccurrences"][];
	resources: Pick<Schemas["Resource"], "id" | "name" | "color">[];
	/** Resources shown; events of other resources are left out */
	activeResourceIds: string[];
	/**
	 * One event per resource (the resources view's lanes) instead of one per booking and
	 * time, which names all its resources. A global restriction is then copied to every
	 * active resource.
	 */
	perResource?: boolean;
}

/**
 * Calendar events from the API's reservations, restrictions and free reservable blocks.
 * Cancelled bookings and reserved blocks are left out.
 */
export function buildCalendarEvents({
	reservations = [],
	restrictions = [],
	blocks = [],
	resources,
	activeResourceIds,
	perResource = false,
}: CalendarSources): CalendarEvent[] {
	const active = new Set(activeResourceIds);
	const names = new Map(resources.map((r) => [r.id, r.name]));
	const colors = new Map(resources.map((r) => [r.id, r.color ?? undefined]));
	const events: CalendarEvent[] = [];
	const seen = new Set<string>();
	/** Adds an event once per key: overlapping duplicates from the API are drawn once */
	const add = (key: string, event: CalendarEvent) => {
		if (seen.has(key)) return;
		seen.add(key);
		events.push(event);
	};
	const span = (o: { start_time: string; end_time: string }) =>
		`${new Date(o.start_time).getTime()}_${new Date(o.end_time).getTime()}`;

	// 1. Reservations: one event per booking and time (or per resource), naming its resources
	for (const res of reservations) {
		if (res.status === "cancelled") continue;
		const groups = new Map<string, typeof res.occurrences>();
		for (const occ of res.occurrences ?? []) {
			if (!active.has(occ.resource_id)) continue;
			const key = perResource ? `${span(occ)}_${occ.resource_id}` : span(occ);
			groups.set(key, [...(groups.get(key) ?? []), occ]);
		}
		for (const [key, group] of groups) {
			const first = group[0];
			add(`res_${res.id}_${key}`, {
				id: first.id,
				reservationId: res.id,
				status: res.status,
				isRestriction: false,
				title: res.title,
				start: new Date(first.start_time),
				end: new Date(first.end_time),
				resourceId: first.resource_id,
				resourceName: [...new Set(group.map((o) => names.get(o.resource_id)))]
					.filter(Boolean)
					.join(", "),
				resourceColor: colors.get(first.resource_id),
				userName: res.user_name ?? undefined,
			});
		}
	}

	// 2. Restrictions, global or bound to resources
	if (active.size > 0) {
		for (const restr of restrictions) {
			const groups = new Map<
				string,
				{
					occ: (typeof restr.occurrences)[number];
					isGlobal: boolean;
					resourceIds: Set<string>;
				}
			>();
			for (const occ of restr.occurrences ?? []) {
				const resId = occ.resource_id;
				if (resId && !active.has(resId)) continue;
				const lanes = perResource ? (resId ? [resId] : [...active]) : [""];
				for (const lane of lanes) {
					const key = perResource ? `${span(occ)}_${lane}` : span(occ);
					const entry = groups.get(key) ?? {
						occ,
						isGlobal: false,
						resourceIds: new Set<string>(),
					};
					if (!resId) entry.isGlobal = true;
					entry.resourceIds.add(perResource ? lane : (resId ?? ""));
					groups.set(key, entry);
				}
			}
			for (const [key, entry] of groups) {
				const lane = perResource ? [...entry.resourceIds][0] : undefined;
				add(`restr_${restr.id}_${key}`, {
					id: lane ? `restr-${entry.occ.id}-${lane}` : `restr-${entry.occ.id}`,
					restrictionId: restr.id,
					isRestriction: true,
					title: restr.title,
					start: new Date(entry.occ.start_time),
					end: new Date(entry.occ.end_time),
					resourceId: lane ?? entry.occ.resource_id ?? "",
					resourceName: entry.isGlobal
						? undefined
						: [...entry.resourceIds]
								.map((id) => names.get(id))
								.filter(Boolean)
								.join(", "),
				});
			}
		}
	}

	// 3. Free reservable blocks, which are clickable to reserve
	for (const block of blocks) {
		for (const occ of block.occurrences) {
			if (occ.reserved || !active.has(occ.resource_id)) continue;
			add(`block-${occ.id}`, {
				id: `block-${occ.id}`,
				blockId: block.id,
				isBlock: true,
				title: block.title,
				start: new Date(occ.start_time),
				end: new Date(occ.end_time),
				resourceId: occ.resource_id,
				resourceName: names.get(occ.resource_id),
				resourceColor: colors.get(occ.resource_id),
			});
		}
	}

	return events;
}

/** Each lane's segments on `day`, from per-resource events (`buildCalendarEvents` with `perResource`) */
export function laneEvents(
	events: CalendarEvent[],
	laneIds: string[],
	day: Date,
): Map<string, DaySegment[]> {
	const lanes = new Map<string, DaySegment[]>(laneIds.map((id) => [id, []]));
	for (const segment of splitEventsByDay(events, day, 1)[0]) {
		lanes.get(segment.resourceId)?.push(segment);
	}
	return lanes;
}

/** Shortest duration a block is drawn as, so very short events stay readable and clickable */
export const MIN_BLOCK_MINUTES = 30;

/** End time used for laying out a segment, stretched to the minimum block length */
const getLayoutEnd = (segment: DaySegment): number =>
	Math.max(
		segment.end.getTime(),
		segment.start.getTime() + MIN_BLOCK_MINUTES * 60_000,
	);

export const getMinutesSinceMidnight = (d: Date): number => {
	return d.getHours() * 60 + d.getMinutes();
};

/**
 * Where a day segment sits on the 24-hour grid, in wall-clock minutes from midnight.
 * The grid labels clock times, so on daylight-saving days (23 or 25 hours long)
 * blocks must follow the clock rather than the elapsed time to line up with the rows.
 */
export const getSegmentGridMinutes = (
	segment: Pick<DaySegment, "start" | "end">,
): { startMins: number; endMins: number } => {
	const realStartMins = getMinutesSinceMidnight(segment.start);
	// A segment ending at the next midnight reaches the bottom of the grid
	const endsNextDay = segment.end.getDate() !== segment.start.getDate();
	const realEndMins = endsNextDay ? 1440 : getMinutesSinceMidnight(segment.end);
	// Draw short (or clock-skipped) events at least MIN_BLOCK_MINUTES tall,
	// moving them up if they would run past the bottom of the grid
	const startMins = Math.min(realStartMins, 1440 - MIN_BLOCK_MINUTES);
	const endMins = Math.max(realEndMins, startMins + MIN_BLOCK_MINUTES);
	return { startMins, endMins };
};

/** Range from Jan 1 00:00 to Dec 31 23:59:59.999 of the current year, in local time */
export const currentYearRange = (): { start: Date; end: Date } => {
	const year = new Date().getFullYear();
	return {
		start: new Date(year, 0, 1),
		end: new Date(year + 1, 0, 1, 0, 0, 0, -1),
	};
};

/**
 * Splits events into per-day segments for `days` columns starting at `rangeStart`,
 * so an event crossing midnight shows up in every day column it covers.
 */
export function splitEventsByDay(
	events: CalendarEvent[],
	rangeStart: Date,
	days: number,
): DaySegment[][] {
	return Array.from({ length: days }, (_, i) => {
		const dayStart = new Date(
			rangeStart.getFullYear(),
			rangeStart.getMonth(),
			rangeStart.getDate() + i,
		);
		const dayEnd = new Date(
			rangeStart.getFullYear(),
			rangeStart.getMonth(),
			rangeStart.getDate() + i + 1,
		);

		return events
			.filter(
				(evt) =>
					evt.start < dayEnd && (evt.end > dayStart || evt.start >= dayStart),
			)
			.map((evt) => ({
				...evt,
				start: evt.start < dayStart ? dayStart : evt.start,
				end: evt.end > dayEnd ? dayEnd : evt.end,
				eventStart: evt.start,
				eventEnd: evt.end,
				continuesBefore: evt.start < dayStart,
				continuesAfter: evt.end > dayEnd,
			}));
	});
}

/** Hour of the next morning up to which an overnight event is not repeated on its second day */
export const OVERNIGHT_TAIL_END_HOUR = 8;

/**
 * Whether a segment is just the early-morning tail of an event that began the previous day
 * and ends by `OVERNIGHT_TAIL_END_HOUR`. Compact views show such events only on the day they start.
 */
export function isOvernightTail(segment: DaySegment): boolean {
	if (!segment.continuesBefore) return false;
	const dayStart = segment.start;
	const previousDay = new Date(
		dayStart.getFullYear(),
		dayStart.getMonth(),
		dayStart.getDate() - 1,
	);
	const tailEnd = new Date(
		dayStart.getFullYear(),
		dayStart.getMonth(),
		dayStart.getDate(),
		OVERNIGHT_TAIL_END_HOUR,
	);
	return segment.eventStart >= previousDay && segment.eventEnd <= tailEnd;
}

/** Whether two segments overlap on the grid, counting the minimum block length */
const overlaps = (a: DaySegment, b: DaySegment): boolean =>
	a.start.getTime() < getLayoutEnd(b) && b.start.getTime() < getLayoutEnd(a);

/**
 * Lays out one day's events side by side. Events that overlap (directly or through each
 * other) form a cluster that splits the day column's width into `cols` columns. With a
 * `grouping`, a key's events share a column where they fit, and keys keep their order
 * from left to right. An event widens into the free columns to its right.
 */
export function layoutDay(
	events: DaySegment[],
	grouping?: EventGrouping,
): PlacedEvent[] {
	const sorted = [...events].sort(
		(a, b) => a.start.getTime() - b.start.getTime(),
	);

	// Chains of overlapping events
	const clusters: DaySegment[][] = [];
	let clusterEnd = 0;
	for (const evt of sorted) {
		const current = clusters[clusters.length - 1];
		if (current && evt.start.getTime() < clusterEnd) {
			current.push(evt);
			clusterEnd = Math.max(clusterEnd, getLayoutEnd(evt));
		} else {
			clusters.push([evt]);
			clusterEnd = getLayoutEnd(evt);
		}
	}

	const placed: PlacedEvent[] = [];

	for (const cluster of clusters) {
		// Place the events key by key (in key order, each key's by start time). An event goes
		// into a column its key already uses if it fits there, else into the first free
		// column. A key's events then share a column and keys keep their left-to-right
		// order, without giving every key columns of its own (which would make them narrow).
		const keyOf = (evt: DaySegment) => (grouping ? grouping.key(evt) : "");
		const ordered = grouping
			? [...cluster].sort(
					(a, b) =>
						grouping.compare(keyOf(a), keyOf(b)) ||
						a.start.getTime() - b.start.getTime(),
				)
			: cluster;

		const columns: DaySegment[][] = [];
		const keyColumns = new Map<string, number[]>();
		const clusterPlaced: PlacedEvent[] = [];
		const fits = (index: number, evt: DaySegment) =>
			!columns[index].some((other) => overlaps(other, evt));
		for (const evt of ordered) {
			const key = keyOf(evt);
			const own = keyColumns.get(key) ?? [];
			let index = own.find((i) => fits(i, evt));
			if (index === undefined) {
				index = columns.findIndex((_, i) => fits(i, evt));
				if (index === -1) {
					index = columns.length;
					columns.push([]);
				}
				own.push(index);
				own.sort((x, y) => x - y);
				keyColumns.set(key, own);
			}
			columns[index].push(evt);
			clusterPlaced.push({ ...evt, col: index + 1, span: 1, cols: 0 });
		}

		// Widen into the following columns while nothing there overlaps
		const cols = columns.length;
		for (const evt of clusterPlaced) {
			evt.cols = cols;
			let next = evt.col; // 0-based index of the column to the right
			while (
				next < cols &&
				!columns[next].some((other) => overlaps(other, evt))
			) {
				next++;
			}
			evt.span = next - evt.col + 1;
		}
		placed.push(...clusterPlaced);
	}

	return placed;
}

/**
 * Per-day lists for compact views (month grid, agenda): only existing reservations (restrictions
 * and bookable blocks belong to the days view), an overnight event ending by morning stays on the
 * day it starts, and each day is sorted by start time.
 */
export function compactEventsByDay(
	events: CalendarEvent[],
	rangeStart: Date,
	days: number,
): DaySegment[][] {
	return splitEventsByDay(
		events.filter((evt) => !evt.isRestriction && !evt.isBlock),
		rangeStart,
		days,
	).map((segments) =>
		segments
			.filter((segment) => !isOvernightTail(segment))
			.sort(
				(a, b) =>
					a.start.getTime() - b.start.getTime() ||
					a.eventStart.getTime() - b.eventStart.getTime(),
			),
	);
}

export interface AgendaDay {
	date: Date;
	segments: DaySegment[];
}

/** Agenda grouping: the days of the range that have reservations, in order, each with its sorted list */
export function groupAgendaByDay(
	events: CalendarEvent[],
	rangeStart: Date,
	days: number,
): AgendaDay[] {
	return compactEventsByDay(events, rangeStart, days)
		.map((segments, i) => ({
			date: new Date(
				rangeStart.getFullYear(),
				rangeStart.getMonth(),
				rangeStart.getDate() + i,
			),
			segments,
		}))
		.filter((day) => day.segments.length > 0);
}

/**
 * Splits a day's list for a cell with room for `max` lines. When everything fits all of it is
 * shown; otherwise the last line is given to a "+N more" link, so `visible.length + 1` lines are
 * used and `hidden` counts the events behind it.
 */
export function splitOverflow<T>(
	items: T[],
	max: number,
): { visible: T[]; hidden: number } {
	if (items.length <= max) return { visible: items, hidden: 0 };
	const visible = items.slice(0, Math.max(0, max - 1));
	return { visible, hidden: items.length - visible.length };
}

/**
 * Index (0-based) of the column showing `now`'s date among `days` columns starting at
 * `rangeStart`, or -1 when today is not in view. The now-line is drawn in this column only.
 */
export function todayColumnIndex(
	rangeStart: Date,
	days: number,
	now: Date,
): number {
	const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
	const first = new Date(
		rangeStart.getFullYear(),
		rangeStart.getMonth(),
		rangeStart.getDate(),
	);
	// Rounding absorbs the 23/25 hour days around daylight saving changes
	const offset = Math.round((today.getTime() - first.getTime()) / 86_400_000);
	return offset >= 0 && offset < days ? offset : -1;
}
