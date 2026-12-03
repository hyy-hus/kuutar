import { describe, expect, it } from "vitest";
import { formatYYYYMMDD } from "./date";
import {
	getPeriodRange,
	getWeekRange,
	shiftWeek,
	splitRange,
	startOfWeek,
} from "./period";

// Runs with TZ=Europe/Helsinki (see vite.config.ts), where clocks change in March and October

describe("startOfWeek", () => {
	it("goes back to Monday, and keeps a Monday", () => {
		expect(formatYYYYMMDD(startOfWeek(new Date(2026, 11, 3)))).toBe(
			"2026-11-30",
		);
		expect(formatYYYYMMDD(startOfWeek(new Date(2026, 10, 30)))).toBe(
			"2026-11-30",
		);
	});

	it("treats Sunday as the last day of the week", () => {
		expect(formatYYYYMMDD(startOfWeek(new Date(2026, 11, 6)))).toBe(
			"2026-11-30",
		);
	});
});

describe("getWeekRange", () => {
	it("covers Monday 00:00 to Sunday 23:59:59.999 local time", () => {
		const { start, endDateISO } = getWeekRange("2026-12-03");
		expect(start).toEqual(new Date(2026, 10, 30));
		expect(new Date(endDateISO)).toEqual(
			new Date(2026, 11, 6, 23, 59, 59, 999),
		);
	});

	it("crosses a year boundary", () => {
		const { start, endDateISO } = getWeekRange("2027-01-01");
		expect(formatYYYYMMDD(start)).toBe("2026-12-28");
		expect(formatYYYYMMDD(new Date(endDateISO))).toBe("2027-01-03");
	});

	it("stays whole over the clock changes", () => {
		// Clocks go forward on 28.3.2027 and back on 31.10.2027
		for (const day of ["2027-03-24", "2027-10-27"]) {
			const { start, endDateISO } = getWeekRange(day);
			const end = new Date(endDateISO);
			expect(end.getHours()).toBe(23);
			expect(end.getDay()).toBe(0);
			expect(start.getHours()).toBe(0);
		}
	});
});

describe("shiftWeek", () => {
	it("moves by calendar weeks", () => {
		expect(shiftWeek(new Date(2026, 11, 28), 1)).toBe("2027-01-04");
		expect(shiftWeek(new Date(2027, 2, 29), -1)).toBe("2027-03-22");
	});
});

describe("getPeriodRange", () => {
	it("keeps snapping a year to January", () => {
		expect(formatYYYYMMDD(getPeriodRange("2026-12-03", 12).start)).toBe(
			"2026-01-01",
		);
	});
});

describe("splitRange", () => {
	const start = new Date("2026-12-01T00:00:00Z");

	it("returns one part for a short span", () => {
		const end = new Date("2027-01-01T00:00:00Z");
		expect(splitRange(start, end, 365)).toEqual([
			{ startISO: start.toISOString(), endISO: end.toISOString() },
		]);
	});

	it("splits a long span into consecutive parts", () => {
		const end = new Date("2028-12-01T00:00:00Z");
		const parts = splitRange(start, end, 365);
		expect(parts).toHaveLength(3);
		expect(parts[0].endISO).toBe(parts[1].startISO);
		expect(parts[2].endISO).toBe(end.toISOString());
	});

	it("returns nothing when the end is not after the start", () => {
		expect(splitRange(start, start, 365)).toEqual([]);
	});
});
