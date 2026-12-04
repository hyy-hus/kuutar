import { describe, expect, it } from "vitest";
import {
	lastReservableDay,
	nextOpeningMonth,
	ruleOfType,
	startsAfterWindow,
} from "./bookingWindow";

// 2 months from 1.12. 09:00 (Helsinki): up to the end of January, February opens on 1.1.
const state = {
	reservable_before: "2027-01-31T22:00:00Z",
	next_opens_at: "2027-01-01T07:00:00Z",
	next_reservable_before: "2027-02-28T22:00:00Z",
};

describe("startsAfterWindow", () => {
	it("allows times that start before the limit", () => {
		expect(startsAfterWindow("2027-01-31T21:59:00Z", state)).toBe(false);
	});

	it("refuses a start at or after the limit", () => {
		expect(startsAfterWindow("2027-01-31T22:00:00Z", state)).toBe(true);
		expect(startsAfterWindow(new Date("2027-02-10T10:00:00Z"), state)).toBe(
			true,
		);
	});

	it("never refuses without a limit", () => {
		expect(startsAfterWindow("2099-01-01T00:00:00Z", undefined)).toBe(false);
		expect(startsAfterWindow("2099-01-01T00:00:00Z", {})).toBe(false);
	});
});

describe("lastReservableDay and nextOpeningMonth", () => {
	// Runs with TZ=Europe/Helsinki
	it("give the last open day and the month that opens next", () => {
		const last = lastReservableDay(state);
		expect([last?.getDate(), last?.getMonth()]).toEqual([31, 0]);
		const next = nextOpeningMonth(state);
		expect([next?.getMonth(), next?.getFullYear()]).toEqual([1, 2027]);
	});

	it("are null without a limit", () => {
		expect(lastReservableDay({})).toBeNull();
		expect(
			nextOpeningMonth({ reservable_before: state.reservable_before }),
		).toBeNull();
	});
});

describe("ruleOfType", () => {
	it("starts each type with sensible numbers", () => {
		expect(ruleOfType("rolling")).toEqual({ type: "rolling", days: 14 });
		expect(ruleOfType("steps")).toEqual({
			type: "steps",
			months: 2,
			open_day: 1,
			open_time: "09:00:00",
		});
		expect(ruleOfType("none")).toEqual({ type: "none" });
	});

	it("starts a last date three months ahead", () => {
		expect(ruleOfType("until", undefined, new Date(2026, 11, 3))).toEqual({
			type: "until",
			date: "2027-03-03",
		});
	});

	it("keeps the numbers when the type stays the same", () => {
		expect(ruleOfType("rolling", { type: "rolling", days: 3 })).toEqual({
			type: "rolling",
			days: 3,
		});
	});
});
