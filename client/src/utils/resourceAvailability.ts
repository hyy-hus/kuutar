// src/utils/resourceAvailability.ts

import type { components } from "#/api/schema";
import { addDays, formatDateTimeLocal } from "./date";
import { resolveDefaultDuration } from "./duration";

type Schemas = components["schemas"];

/** Where a resource stands at one moment, for the "free now" lists */
export type Availability =
	/** Nothing covers now; `until` is the next booking or restriction today (null: rest of the day) */
	| { kind: "free"; until: Date | null }
	/** A blocks-only resource with an unreserved block covering now */
	| { kind: "freeBlock"; start: Date; until: Date }
	/** A confirmed booking covers now; `until` is the end of the back-to-back busy run */
	| { kind: "busy"; until: Date }
	/** A restriction covers now */
	| { kind: "restricted"; until: Date }
	/** A blocks-only resource without a free block now; `nextAt` is the next one today */
	| { kind: "noBlock"; nextAt: Date | null };

export type AvailabilityResource = Pick<
	Schemas["Resource"],
	| "id"
	| "can_reserve"
	| "blocks_only"
	| "booking_window_state"
	| "default_duration_minutes"
	| "min_duration_minutes"
	| "max_duration_minutes"
>;

interface AvailabilitySources {
	resources: AvailabilityResource[];
	reservations?: Schemas["ReservationWithOccurrences"][];
	restrictions?: Schemas["RestrictionWithOccurrences"][];
	blocks?: Schemas["ReservableBlockWithOccurrences"][];
	now: Date;
	isAdmin: boolean;
}

interface Interval {
	start: number;
	end: number;
}

const interval = (o: { start_time: string; end_time: string }): Interval => ({
	start: new Date(o.start_time).getTime(),
	end: new Date(o.end_time).getTime(),
});

const covers = (i: Interval, t: number) => i.start <= t && t < i.end;

/** End of the run of intervals that covers `t`, following back-to-back ones */
function runEnd(intervals: Interval[], t: number): number {
	let end = t;
	let extended = true;
	while (extended) {
		extended = false;
		for (const i of intervals) {
			if (i.start <= end && i.end > end) {
				end = i.end;
				extended = true;
			}
		}
	}
	return end;
}

/** Whether the user may book the resource now at all; resources they can't are left out */
function canBookNow(
	resource: AvailabilityResource,
	now: Date,
	isAdmin: boolean,
): boolean {
	if (isAdmin) return true;
	if (resource.can_reserve === false) return false;
	const before = resource.booking_window_state?.reservable_before;
	return !before || new Date(before).getTime() > now.getTime();
}

/**
 * Availability of each resource the user can book, at `now`. Confirmed bookings and
 * restrictions (the resource's own and global ones) make a resource taken; pending requests
 * don't. Blocks-only resources are free only inside an unreserved block (admins excepted).
 */
export function resourceAvailability({
	resources,
	reservations = [],
	restrictions = [],
	blocks = [],
	now,
	isAdmin,
}: AvailabilitySources): Map<string, Availability> {
	const t = now.getTime();
	const endOfDay = addDays(now, 1).getTime();

	const bookings = new Map<string, Interval[]>();
	for (const res of reservations) {
		if (res.status !== "confirmed") continue;
		for (const occ of res.occurrences ?? []) {
			const list = bookings.get(occ.resource_id) ?? [];
			list.push(interval(occ));
			bookings.set(occ.resource_id, list);
		}
	}

	const globalRestrictions: Interval[] = [];
	const resourceRestrictions = new Map<string, Interval[]>();
	for (const restr of restrictions) {
		for (const occ of restr.occurrences ?? []) {
			if (!occ.resource_id) {
				globalRestrictions.push(interval(occ));
				continue;
			}
			const list = resourceRestrictions.get(occ.resource_id) ?? [];
			list.push(interval(occ));
			resourceRestrictions.set(occ.resource_id, list);
		}
	}

	const freeBlocks = new Map<string, Interval[]>();
	for (const block of blocks) {
		for (const occ of block.occurrences) {
			if (occ.reserved) continue;
			const list = freeBlocks.get(occ.resource_id) ?? [];
			list.push(interval(occ));
			freeBlocks.set(occ.resource_id, list);
		}
	}

	const result = new Map<string, Availability>();
	for (const resource of resources) {
		if (!canBookNow(resource, now, isAdmin)) continue;

		const restricted = [
			...globalRestrictions,
			...(resourceRestrictions.get(resource.id) ?? []),
		];
		const booked = bookings.get(resource.id) ?? [];
		const taken = [...restricted, ...booked];

		if (taken.some((i) => covers(i, t))) {
			const until = new Date(runEnd(taken, t));
			result.set(
				resource.id,
				restricted.some((i) => covers(i, t))
					? { kind: "restricted", until }
					: { kind: "busy", until },
			);
			continue;
		}

		if (resource.blocks_only && !isAdmin) {
			const resourceBlocks = freeBlocks.get(resource.id) ?? [];
			const current = resourceBlocks.find((i) => covers(i, t));
			if (current) {
				result.set(resource.id, {
					kind: "freeBlock",
					start: new Date(current.start),
					until: new Date(current.end),
				});
			} else {
				const next = resourceBlocks
					.map((i) => i.start)
					.filter((start) => start > t && start < endOfDay)
					.sort((a, b) => a - b)[0];
				result.set(resource.id, {
					kind: "noBlock",
					nextAt: next === undefined ? null : new Date(next),
				});
			}
			continue;
		}

		const next = taken
			.map((i) => i.start)
			.filter((start) => start > t && start < endOfDay)
			.sort((a, b) => a - b)[0];
		result.set(resource.id, {
			kind: "free",
			until: next === undefined ? null : new Date(next),
		});
	}
	return result;
}

/** Shortest "book now" slot worth offering, in minutes */
const MIN_SLOT_MINUTES = 15;
/** Booking length when the resource sets no default */
const FALLBACK_MINUTES = 60;

/** `date` rounded up to the next quarter hour (unchanged when already on one) */
export function nextQuarterHour(date: Date): Date {
	const rounded = new Date(date);
	rounded.setSeconds(0, 0);
	const minutes = rounded.getMinutes();
	const up = Math.ceil(minutes / 15) * 15;
	if (up !== minutes || date.getSeconds() || date.getMilliseconds()) {
		rounded.setMinutes(up === minutes ? up + 15 : up);
	}
	return rounded;
}

/**
 * The booking form's start and end for booking the resource right away: from the next
 * quarter hour for its default length, up to when it is taken next; a free block as a whole.
 * Null when there is no slot worth offering.
 */
export function bookNowSlot(
	resource: AvailabilityResource,
	availability: Availability,
	now: Date,
): { start_time: string; end_time: string } | null {
	if (availability.kind === "freeBlock") {
		return {
			start_time: formatDateTimeLocal(availability.start),
			end_time: formatDateTimeLocal(availability.until),
		};
	}
	if (availability.kind !== "free") return null;

	const start = nextQuarterHour(now);
	const minutes = resolveDefaultDuration([resource]) ?? FALLBACK_MINUTES;
	let end = new Date(start.getTime() + minutes * 60_000);
	if (availability.until && availability.until < end) end = availability.until;

	const length = (end.getTime() - start.getTime()) / 60_000;
	if (length < MIN_SLOT_MINUTES) return null;
	if (resource.min_duration_minutes && length < resource.min_duration_minutes)
		return null;
	return {
		start_time: formatDateTimeLocal(start),
		end_time: formatDateTimeLocal(end),
	};
}
