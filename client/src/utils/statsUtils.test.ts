import { describe, expect, it } from "vitest";
import {
	DEFAULT_STATS_LENGTH,
	formatBucket,
	formatPercent,
	formatRating,
	formatWait,
	getStatsPeriod,
	heatLevel,
	parseResourceIds,
	parseStatsLength,
	ratingRows,
	visibleHours,
} from "./statsUtils";

describe("parseStatsLength", () => {
	it("accepts weeks and supported month counts", () => {
		expect(parseStatsLength("week")).toBe("week");
		for (const m of [1, 3, 6, 12]) expect(parseStatsLength(m)).toBe(m);
	});

	it("falls back to the default", () => {
		for (const v of [undefined, "", "forever", 2, null, "3"]) {
			expect(parseStatsLength(v)).toBe(DEFAULT_STATS_LENGTH);
		}
	});
});

describe("getStatsPeriod", () => {
	it("covers whole calendar months with an exclusive end", () => {
		const { start, from, to } = getStatsPeriod("2026-02-14", 3);
		expect(start).toEqual(new Date(2026, 1, 1));
		expect(from).toBe(new Date(2026, 1, 1).toISOString());
		expect(to).toBe(new Date(2026, 4, 1).toISOString());
	});

	it("covers a Monday-to-Sunday week", () => {
		// 2026-12-09 is a Wednesday
		const { start, to } = getStatsPeriod("2026-12-09", "week");
		expect(start).toEqual(new Date(2026, 11, 7));
		expect(to).toBe(new Date(2026, 11, 14).toISOString());
	});
});

describe("parseResourceIds", () => {
	it("reads lists and comma-separated strings", () => {
		expect(parseResourceIds(["a", "b"])).toEqual(["a", "b"]);
		expect(parseResourceIds("a,b,")).toEqual(["a", "b"]);
		expect(parseResourceIds(undefined)).toBeUndefined();
		expect(parseResourceIds(5)).toBeUndefined();
	});
});

describe("heatLevel", () => {
	it("is 0 for empty cells or no data", () => {
		expect(heatLevel(0, 10)).toBe(0);
		expect(heatLevel(5, 0)).toBe(0);
	});

	it("scales between 1 and 4", () => {
		expect(heatLevel(1, 100)).toBe(1);
		expect(heatLevel(50, 100)).toBe(2);
		expect(heatLevel(75, 100)).toBe(3);
		expect(heatLevel(100, 100)).toBe(4);
	});
});

describe("visibleHours", () => {
	const cells = [
		{ hour: 9, hours: 1 },
		{ hour: 12, hours: 0 },
		{ hour: 17, hours: 2 },
	];

	it("shows the whole day by default", () => {
		expect(visibleHours(cells, false)).toHaveLength(24);
	});

	it("trims to the first and last busy hour", () => {
		expect(visibleHours(cells, true)).toEqual([
			9, 10, 11, 12, 13, 14, 15, 16, 17,
		]);
	});

	it("keeps the whole day when nothing is booked", () => {
		expect(visibleHours([{ hour: 3, hours: 0 }], true)).toHaveLength(24);
	});
});

describe("formatBucket", () => {
	it("labels days and weeks by date and months by month", () => {
		expect(formatBucket("2026-03-05", "day", "fi")).toBe("5.3.");
		expect(formatBucket("2026-03-02", "week", "en-US")).toBe("3/2");
		expect(formatBucket("2026-03-01", "month", "en-US")).toContain("26");
		expect(formatBucket("garbage", "day", "en")).toBe("garbage");
	});
});

describe("formatPercent", () => {
	it("keeps one decimal for small shares", () => {
		expect(formatPercent(0.034, "en-US")).toBe("3.4%");
		expect(formatPercent(0.42, "en-US")).toBe("42%");
		expect(formatPercent(0, "en-US")).toBe("0%");
	});
});

describe("formatWait", () => {
	it("picks minutes, hours or days", () => {
		expect(formatWait(0.25, "en-US")).toBe("15 min");
		expect(formatWait(10.5, "en-US")).toBe("10.5 hr");
		expect(formatWait(72, "en-US")).toBe("3 days");
	});
});

describe("formatRating", () => {
	it("shows one decimal in the locale", () => {
		expect(formatRating(4.25, "en")).toBe("4.3");
		expect(formatRating(4, "fi")).toBe("4,0");
	});

	it("shows a dash without answers", () => {
		expect(formatRating(null, "en")).toBe("–");
		expect(formatRating(undefined, "en")).toBe("–");
	});
});

describe("ratingRows", () => {
	it("lists ratings from 5 down to 1", () => {
		expect(ratingRows([1, 0, 2, 0, 5])).toEqual([
			{ rating: 5, count: 5 },
			{ rating: 4, count: 0 },
			{ rating: 3, count: 2 },
			{ rating: 2, count: 0 },
			{ rating: 1, count: 1 },
		]);
	});

	it("treats missing entries as zero", () => {
		expect(ratingRows([]).every((r) => r.count === 0)).toBe(true);
	});
});
