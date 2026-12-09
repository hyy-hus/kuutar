import { describe, expect, it } from "vitest";
import type { components } from "#/api/schema";
import { makeReservation, makeResource } from "#/test/fixtures";
import {
	buildCalendarEvents,
	type CalendarEvent,
	type DaySegment,
	eventGrouping,
	groupAgendaByDay,
	isOvernightTail,
	laneEvents,
	layoutDay,
	splitEventsByDay,
	splitOverflow,
	todayColumnIndex,
} from "./calendarUtils";

const event = (start: Date, end: Date): CalendarEvent => ({
	id: "e",
	title: "Event",
	start,
	end,
	resourceId: "r",
});

/** Segments of the second day for an event, given the days it is split into */
const secondDay = (e: CalendarEvent) =>
	splitEventsByDay([e], new Date(2026, 9, 5), 3)[1];

describe("isOvernightTail", () => {
	it("hides an evening event that ends by 8am", () => {
		const [segment] = secondDay(
			event(new Date(2026, 9, 5, 22), new Date(2026, 9, 6, 8)),
		);
		expect(isOvernightTail(segment)).toBe(true);
	});

	it("keeps an event running past 8am", () => {
		const [segment] = secondDay(
			event(new Date(2026, 9, 5, 22), new Date(2026, 9, 6, 8, 30)),
		);
		expect(isOvernightTail(segment)).toBe(false);
	});

	it("keeps the middle day of an event spanning several days", () => {
		const e = event(new Date(2026, 9, 5, 22), new Date(2026, 9, 7, 6));
		expect(isOvernightTail(secondDay(e)[0])).toBe(false);
	});

	it("never hides the day an event starts on", () => {
		const [segment] = splitEventsByDay(
			[event(new Date(2026, 9, 5, 22), new Date(2026, 9, 6, 2))],
			new Date(2026, 9, 5),
			1,
		)[0];
		expect(isOvernightTail(segment)).toBe(false);
	});
});

describe("groupAgendaByDay", () => {
	const start = new Date(2026, 10, 1);
	const at = (id: string, day: number, hour: number, over = {}) => ({
		...event(new Date(2026, 10, day, hour), new Date(2026, 10, day, hour + 1)),
		id,
		...over,
	});

	it("skips empty days and sorts each day by start time", () => {
		const groups = groupAgendaByDay(
			[at("late", 5, 20), at("early", 5, 8), at("other", 9, 12)],
			start,
			30,
		);
		expect(groups.map((g) => g.date.getDate())).toEqual([5, 9]);
		expect(groups[0].segments.map((s) => s.id)).toEqual(["early", "late"]);
	});

	it("leaves out restrictions and bookable blocks", () => {
		const groups = groupAgendaByDay(
			[
				at("r", 5, 8, { isRestriction: true }),
				at("b", 5, 9, { isBlock: true }),
			],
			start,
			30,
		);
		expect(groups).toEqual([]);
	});

	it("lists a multi-day event on each day it touches", () => {
		const groups = groupAgendaByDay(
			[event(new Date(2026, 10, 3, 10), new Date(2026, 10, 5, 16))],
			start,
			30,
		);
		expect(groups.map((g) => g.date.getDate())).toEqual([3, 4, 5]);
	});
});

describe("splitOverflow", () => {
	it("shows everything that fits", () => {
		expect(splitOverflow([1, 2, 3], 3)).toEqual({
			visible: [1, 2, 3],
			hidden: 0,
		});
	});

	it("gives the last line to the +N more link", () => {
		expect(splitOverflow([1, 2, 3, 4, 5], 3)).toEqual({
			visible: [1, 2],
			hidden: 3,
		});
	});
});

describe("todayColumnIndex", () => {
	const start = new Date(2026, 10, 9); // Monday
	it("finds today's column", () => {
		expect(todayColumnIndex(start, 5, new Date(2026, 10, 11, 14, 30))).toBe(2);
	});

	it("is -1 when today is outside the range", () => {
		expect(todayColumnIndex(start, 3, new Date(2026, 10, 12))).toBe(-1);
		expect(todayColumnIndex(start, 3, new Date(2026, 10, 8))).toBe(-1);
	});
});

describe("layoutDay", () => {
	/** A segment on 2026-10-05 from `from` to `to` (hours, fractions allowed) */
	const seg = (
		id: string,
		from: number,
		to: number,
		extra: Partial<CalendarEvent> = {},
	): DaySegment => {
		const at = (h: number) =>
			new Date(2026, 9, 5, Math.floor(h), Math.round((h % 1) * 60));
		return {
			id,
			title: id,
			start: at(from),
			end: at(to),
			eventStart: at(from),
			eventEnd: at(to),
			continuesBefore: false,
			continuesAfter: false,
			resourceId: "r1",
			...extra,
		};
	};
	/** `id -> [col, span, cols]` for compact assertions */
	const layout = (placed: ReturnType<typeof layoutDay>) =>
		Object.fromEntries(placed.map((p) => [p.id, [p.col, p.span, p.cols]]));

	it("gives a lone event the whole width", () => {
		expect(layout(layoutDay([seg("a", 9, 10)]))).toEqual({ a: [1, 1, 1] });
	});

	it("places overlapping events side by side by start time", () => {
		const placed = layoutDay([
			seg("b", 9.5, 11),
			seg("a", 9, 10),
			seg("c", 10, 11),
		]);
		// c starts when a ends, so it reuses a's column
		expect(layout(placed)).toEqual({
			a: [1, 1, 2],
			b: [2, 1, 2],
			c: [1, 1, 2],
		});
	});

	it("widens an event into free columns, stopping at a busy one", () => {
		const placed = layoutDay([
			seg("a", 9, 12),
			seg("b", 9, 10),
			seg("c", 9, 10),
			seg("d", 10, 11),
			seg("e", 11, 12),
		]);
		// d takes column 2 after b; column 3 is free from 10, c's column is busy again
		expect(layout(placed)).toEqual({
			a: [1, 1, 3],
			b: [2, 1, 3],
			c: [3, 1, 3],
			d: [2, 2, 3],
			e: [2, 2, 3],
		});
	});

	it("sizes each overlap cluster on its own", () => {
		const placed = layoutDay([
			seg("a", 8, 9),
			seg("b", 8, 9),
			seg("c", 13, 14),
			seg("d", 13, 14),
			seg("e", 13, 14),
			seg("f", 16, 17),
		]);
		expect(layout(placed)).toEqual({
			a: [1, 1, 2],
			b: [2, 1, 2],
			c: [1, 1, 3],
			d: [2, 1, 3],
			e: [3, 1, 3],
			f: [1, 1, 1],
		});
	});

	it("keeps resources in order across clusters", () => {
		const grouping = eventGrouping("resource", ["r1", "r2"], "fi");
		const placed = layoutDay(
			[
				seg("x1", 9, 11, { resourceId: "r2" }),
				seg("a1", 9.5, 11, { resourceId: "r1" }),
				seg("x2", 10, 11, { resourceId: "r2" }),
				seg("a2", 14, 15, { resourceId: "r1" }),
				seg("x3", 14, 15, { resourceId: "r2" }),
			],
			grouping,
		);
		// r1 comes first in both clusters, and r2's two events sit next to each other
		expect(layout(placed)).toEqual({
			a1: [1, 1, 3],
			x1: [2, 1, 3],
			x2: [3, 1, 3],
			a2: [1, 1, 2],
			x3: [2, 1, 2],
		});
	});

	it("keeps a resource in one column and reuses other resources' free columns", () => {
		const grouping = eventGrouping("resource", ["r1", "r2", "r3"], "fi");
		const placed = layoutDay(
			[
				seg("a", 9, 12, { resourceId: "r1" }),
				seg("b", 9, 10, { resourceId: "r2" }),
				seg("c", 10, 11, { resourceId: "r3" }),
				seg("d", 11, 12, { resourceId: "r3" }),
			],
			grouping,
		);
		// c fits under b, so r3 needs no column of its own; d follows c in r3's column
		expect(layout(placed)).toEqual({
			a: [1, 1, 2],
			b: [2, 1, 2],
			c: [2, 1, 2],
			d: [2, 1, 2],
		});
	});

	it("puts a free block next to its resource and global restrictions last", () => {
		const grouping = eventGrouping("resource", ["r1", "r2"], "fi");
		const placed = layoutDay(
			[
				seg("global", 9, 10, { resourceId: "", isRestriction: true }),
				seg("r2", 9, 10, { resourceId: "r2" }),
				seg("block1", 9, 10, { resourceId: "r1", isBlock: true }),
				seg("r1", 9, 10, { resourceId: "r1" }),
			],
			grouping,
		);
		const cols = Object.fromEntries(placed.map((p) => [p.id, p.col]));
		expect(cols.global).toBe(4);
		expect(cols.r2).toBe(3);
		expect([cols.block1, cols.r1].sort()).toEqual([1, 2]);
	});

	it("groups by booker name, with unnamed bookings after named ones", () => {
		const grouping = eventGrouping("booker", [], "fi");
		const placed = layoutDay(
			[
				seg("outlook", 9, 10, { reservationId: "o" }),
				seg("bea1", 9, 10, { userName: "Bea", reservationId: "1" }),
				seg("aino", 9, 10, { userName: "Aino", reservationId: "2" }),
				seg("bea2", 9.5, 10, {
					userName: "Bea",
					reservationId: "3",
					resourceId: "r2",
				}),
				seg("block", 9, 10, { isBlock: true }),
			],
			grouping,
		);
		const cols = Object.fromEntries(placed.map((p) => [p.id, p.col]));
		expect(cols).toEqual({ aino: 1, bea1: 2, bea2: 3, outlook: 4, block: 5 });
	});

	it("keeps the plain layout when grouping by time", () => {
		expect(eventGrouping("time", ["r1"], "fi")).toBeUndefined();
	});
});

describe("buildCalendarEvents", () => {
	type Schemas = components["schemas"];
	const NOW = "2026-11-01T00:00:00Z";
	const r1 = makeResource({ id: "r1", name: "Sauna", color: "sky" });
	const r2 = makeResource({ id: "r2", name: "Sali" });
	const r3 = makeResource({ id: "r3", name: "Kamera" });
	const resources = [r1, r2, r3];
	const at = (h: number) => new Date(2026, 10, 10, h).toISOString();

	/** A booking of the given resources from 10 to 12 */
	const booking = (
		id: string,
		resourceIds: string[],
		status: Schemas["ReservationStatus"] = "confirmed",
	): Schemas["ReservationWithOccurrences"] => ({
		...makeReservation({ id, status, user_name: "Aino" }),
		occurrences: resourceIds.map((resource_id) => ({
			id: `${id}-${resource_id}`,
			reservation_id: id,
			resource_id,
			start_time: at(10),
			end_time: at(12),
			created_at: NOW,
		})),
	});

	const restriction = (
		resourceIds: (string | null)[],
	): Schemas["RestrictionWithOccurrences"] => ({
		id: "x",
		title: "Siivous",
		exempt_group_ids: [],
		created_at: NOW,
		updated_at: NOW,
		occurrences: resourceIds.map((resource_id, i) => ({
			id: `x${i}`,
			restriction_id: "x",
			resource_id,
			start_time: at(8),
			end_time: at(9),
			created_at: NOW,
		})),
	});

	const block = (
		reserved: boolean,
	): Schemas["ReservableBlockWithOccurrences"] => ({
		id: "b",
		title: "Vuoro",
		created_at: NOW,
		updated_at: NOW,
		occurrences: [
			{
				id: "b0",
				block_id: "b",
				resource_id: "r1",
				reserved,
				start_time: at(14),
				end_time: at(16),
				created_at: NOW,
			},
		],
	});

	const all = ["r1", "r2", "r3"];

	it("draws a multi-resource booking once, naming its resources", () => {
		const events = buildCalendarEvents({
			reservations: [booking("a", ["r1", "r2"])],
			resources,
			activeResourceIds: all,
		});
		expect(events).toHaveLength(1);
		expect(events[0]).toMatchObject({
			reservationId: "a",
			resourceId: "r1",
			resourceName: "Sauna, Sali",
			resourceColor: "sky",
			userName: "Aino",
		});
	});

	it("draws a multi-resource booking in each resource's lane", () => {
		const events = buildCalendarEvents({
			reservations: [booking("a", ["r1", "r2"])],
			resources,
			activeResourceIds: all,
			perResource: true,
		});
		expect(events.map((e) => [e.resourceId, e.resourceName])).toEqual([
			["r1", "Sauna"],
			["r2", "Sali"],
		]);
		expect(new Set(events.map((e) => e.id)).size).toBe(2);
	});

	it("leaves out cancelled bookings and unselected resources", () => {
		const events = buildCalendarEvents({
			reservations: [booking("a", ["r1"], "cancelled"), booking("b", ["r3"])],
			resources,
			activeResourceIds: ["r1", "r2"],
		});
		expect(events).toEqual([]);
	});

	it("draws a global restriction once, or once per lane", () => {
		const merged = buildCalendarEvents({
			restrictions: [restriction([null])],
			resources,
			activeResourceIds: ["r1", "r2"],
		});
		expect(merged).toHaveLength(1);
		expect(merged[0].resourceName).toBeUndefined();

		const lanes = buildCalendarEvents({
			restrictions: [restriction([null])],
			resources,
			activeResourceIds: ["r1", "r2"],
			perResource: true,
		});
		expect(lanes.map((e) => e.resourceId)).toEqual(["r1", "r2"]);
		expect(new Set(lanes.map((e) => e.id)).size).toBe(2);
	});

	it("puts a resource restriction on its resources only", () => {
		const merged = buildCalendarEvents({
			restrictions: [restriction(["r1", "r2", "r3"])],
			resources,
			activeResourceIds: ["r1", "r2"],
		});
		expect(merged).toHaveLength(1);
		expect(merged[0].resourceName).toBe("Sauna, Sali");

		const lanes = buildCalendarEvents({
			restrictions: [restriction(["r1", "r3"])],
			resources,
			activeResourceIds: ["r1", "r2"],
			perResource: true,
		});
		expect(lanes.map((e) => [e.resourceId, e.resourceName])).toEqual([
			["r1", "Sauna"],
		]);
	});

	it("shows free blocks and skips reserved ones", () => {
		const free = buildCalendarEvents({
			blocks: [block(false)],
			resources,
			activeResourceIds: all,
		});
		expect(free).toMatchObject([
			{ id: "block-b0", isBlock: true, resourceId: "r1" },
		]);
		expect(
			buildCalendarEvents({
				blocks: [block(true)],
				resources,
				activeResourceIds: all,
			}),
		).toEqual([]);
	});

	it("splits per-resource events into lanes, with empty lanes kept", () => {
		const events = buildCalendarEvents({
			reservations: [booking("a", ["r1", "r2"])],
			resources,
			activeResourceIds: all,
			perResource: true,
		});
		const lanes = laneEvents(events, all, new Date(2026, 10, 10));
		expect([...lanes.keys()]).toEqual(all);
		expect(lanes.get("r1")).toHaveLength(1);
		expect(lanes.get("r2")).toHaveLength(1);
		expect(lanes.get("r3")).toEqual([]);
		expect(laneEvents(events, all, new Date(2026, 10, 11)).get("r1")).toEqual(
			[],
		);
	});
});
