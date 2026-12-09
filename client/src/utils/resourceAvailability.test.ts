import { describe, expect, it } from "vitest";
import type { components } from "#/api/schema";
import { makeReservation, makeResource } from "#/test/fixtures";
import {
	bookNowSlot,
	nextQuarterHour,
	resourceAvailability,
} from "./resourceAvailability";

type Schemas = components["schemas"];

const CREATED = "2026-11-01T00:00:00Z";
/** Local time on Tue 10 Nov 2026, hours with fractions */
const at = (h: number, day = 10) =>
	new Date(2026, 10, day, Math.floor(h), Math.round((h % 1) * 60));
const now = at(13);

const room = makeResource({ id: "room" });

const booking = (
	from: number,
	to: number,
	status: Schemas["ReservationStatus"] = "confirmed",
	resourceId = "room",
	{ fromDay = 10, toDay = 10 } = {},
): Schemas["ReservationWithOccurrences"] => {
	const id = `${status}-${from}-${to}-${fromDay}`;
	return {
		...makeReservation({ id, status }),
		occurrences: [
			{
				id: `${id}-occ`,
				reservation_id: id,
				resource_id: resourceId,
				start_time: at(from, fromDay).toISOString(),
				end_time: at(to, toDay).toISOString(),
				created_at: CREATED,
			},
		],
	};
};

const restriction = (
	from: number,
	to: number,
	resourceId: string | null = "room",
): Schemas["RestrictionWithOccurrences"] => ({
	id: `x-${from}`,
	title: "Siivous",
	exempt_group_ids: [],
	created_at: CREATED,
	updated_at: CREATED,
	occurrences: [
		{
			id: `x-${from}-occ`,
			restriction_id: `x-${from}`,
			resource_id: resourceId,
			start_time: at(from).toISOString(),
			end_time: at(to).toISOString(),
			created_at: CREATED,
		},
	],
});

const block = (
	from: number,
	to: number,
	reserved = false,
	resourceId = "room",
): Schemas["ReservableBlockWithOccurrences"] => ({
	id: `b-${from}`,
	title: "Vuoro",
	created_at: CREATED,
	updated_at: CREATED,
	occurrences: [
		{
			id: `b-${from}-occ`,
			block_id: `b-${from}`,
			resource_id: resourceId,
			reserved,
			start_time: at(from).toISOString(),
			end_time: at(to).toISOString(),
			created_at: CREATED,
		},
	],
});

/** Availability of the one room */
const of = (
	sources: Partial<Parameters<typeof resourceAvailability>[0]> = {},
) =>
	resourceAvailability({
		resources: [room],
		now,
		isAdmin: false,
		...sources,
	}).get("room");

describe("resourceAvailability", () => {
	it("is free for the rest of the day with nothing booked", () => {
		expect(of()).toEqual({ kind: "free", until: null });
	});

	it("is free until the next confirmed booking or restriction today", () => {
		expect(of({ reservations: [booking(16, 18)] })).toEqual({
			kind: "free",
			until: at(16),
		});
		expect(
			of({
				reservations: [booking(16, 18)],
				restrictions: [restriction(15, 15.5, null)],
			}),
		).toEqual({ kind: "free", until: at(15) });
		// Tomorrow's booking doesn't end today's free time
		expect(
			of({
				reservations: [
					booking(9, 10, "confirmed", "room", { fromDay: 11, toDay: 11 }),
				],
			}),
		).toEqual({ kind: "free", until: null });
	});

	it("doesn't count pending or cancelled bookings, or other resources", () => {
		expect(
			of({
				reservations: [
					booking(12, 14, "pending"),
					booking(12, 14, "cancelled"),
					booking(12, 14, "confirmed", "other"),
				],
			}),
		).toEqual({ kind: "free", until: null });
	});

	it("is busy while a confirmed booking covers now, through back-to-back ones", () => {
		expect(of({ reservations: [booking(12, 14)] })).toEqual({
			kind: "busy",
			until: at(14),
		});
		expect(
			of({
				reservations: [booking(12, 14), booking(14, 15)],
				restrictions: [restriction(15, 16)],
			}),
		).toEqual({ kind: "busy", until: at(16) });
	});

	it("is free from the moment a booking ends", () => {
		expect(of({ reservations: [booking(12, 13)] })).toEqual({
			kind: "free",
			until: null,
		});
	});

	it("covers now with an overnight booking", () => {
		expect(
			of({
				reservations: [
					booking(20, 14, "confirmed", "room", { fromDay: 9, toDay: 10 }),
				],
			}),
		).toEqual({ kind: "busy", until: at(14) });
	});

	it("is restricted under a resource or global restriction", () => {
		expect(of({ restrictions: [restriction(12, 14)] })).toEqual({
			kind: "restricted",
			until: at(14),
		});
		expect(
			of({
				restrictions: [restriction(12, 14, null)],
				reservations: [booking(12, 15)],
			}),
		).toEqual({ kind: "restricted", until: at(15) });
	});

	it("leaves out resources the user can't book", () => {
		expect(
			of({ resources: [{ ...room, can_reserve: false }] }),
		).toBeUndefined();
		// The booking window ends before now
		expect(
			of({
				resources: [
					{
						...room,
						booking_window_state: { reservable_before: at(12).toISOString() },
					},
				],
			}),
		).toBeUndefined();
		// Admins can book anything
		expect(
			of({ resources: [{ ...room, can_reserve: false }], isAdmin: true }),
		).toEqual({ kind: "free", until: null });
	});

	it("needs a free block for a blocks-only resource", () => {
		const blocksOnly = [{ ...room, blocks_only: true }];
		expect(of({ resources: blocksOnly, blocks: [block(12, 16)] })).toEqual({
			kind: "freeBlock",
			start: at(12),
			until: at(16),
		});
		expect(
			of({
				resources: blocksOnly,
				blocks: [block(12, 16, true), block(17, 20), block(15, 16)],
			}),
		).toEqual({ kind: "noBlock", nextAt: at(15) });
		expect(of({ resources: blocksOnly })).toEqual({
			kind: "noBlock",
			nextAt: null,
		});
		// Admins book blocks-only resources freely
		expect(of({ resources: blocksOnly, isAdmin: true })).toEqual({
			kind: "free",
			until: null,
		});
	});
});

describe("nextQuarterHour", () => {
	it("rounds up to the next quarter hour", () => {
		expect(nextQuarterHour(at(13))).toEqual(at(13));
		expect(nextQuarterHour(new Date(2026, 10, 10, 13, 1))).toEqual(at(13.25));
		expect(nextQuarterHour(new Date(2026, 10, 10, 13, 15, 20))).toEqual(
			at(13.5),
		);
		expect(nextQuarterHour(new Date(2026, 10, 10, 13, 50))).toEqual(at(14));
	});
});

describe("bookNowSlot", () => {
	const later = new Date(2026, 10, 10, 13, 5);

	it("offers the default length from the next quarter hour", () => {
		expect(bookNowSlot(room, { kind: "free", until: null }, later)).toEqual({
			start_time: "2026-11-10T13:15",
			end_time: "2026-11-10T14:15",
		});
		expect(
			bookNowSlot(
				{ ...room, default_duration_minutes: 120 },
				{ kind: "free", until: null },
				later,
			),
		).toEqual({ start_time: "2026-11-10T13:15", end_time: "2026-11-10T15:15" });
	});

	it("ends the slot when the resource is taken next", () => {
		expect(
			bookNowSlot(room, { kind: "free", until: at(13.75) }, later),
		).toEqual({ start_time: "2026-11-10T13:15", end_time: "2026-11-10T13:45" });
	});

	it("offers nothing when too little time is left", () => {
		expect(
			bookNowSlot(room, { kind: "free", until: at(13.25) }, later),
		).toBeNull();
		expect(
			bookNowSlot(
				{ ...room, min_duration_minutes: 60 },
				{ kind: "free", until: at(13.75) },
				later,
			),
		).toBeNull();
		expect(
			bookNowSlot(room, { kind: "busy", until: at(14) }, later),
		).toBeNull();
	});

	it("offers a free block as a whole", () => {
		expect(
			bookNowSlot(
				room,
				{ kind: "freeBlock", start: at(12), until: at(16) },
				later,
			),
		).toEqual({ start_time: "2026-11-10T12:00", end_time: "2026-11-10T16:00" });
	});
});
