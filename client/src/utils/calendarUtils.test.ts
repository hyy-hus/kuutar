import { describe, expect, it } from "vitest";
import {
	type CalendarEvent,
	type DaySegment,
	eventGrouping,
	groupAgendaByDay,
	isOvernightTail,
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
