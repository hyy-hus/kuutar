import { describe, expect, it } from "vitest";
import { formatDeliveryTime, percentOf } from "./deliveryTime";

describe("formatDeliveryTime", () => {
	it("uses the largest sensible unit", () => {
		expect(formatDeliveryTime(8.4, "en")).toBe("8 sec");
		expect(formatDeliveryTime(240, "en")).toBe("4 min");
		expect(formatDeliveryTime(2 * 3600, "en")).toBe("2 hr");
		expect(formatDeliveryTime(2 * 3600 + 15 * 60, "en")).toBe("2 hr 15 min");
	});

	it("rounds to whole units", () => {
		expect(formatDeliveryTime(59.6, "en")).toBe("1 min");
		expect(formatDeliveryTime(89, "en")).toBe("1 min");
	});

	it("returns null without a value", () => {
		expect(formatDeliveryTime(null, "en")).toBeNull();
		expect(formatDeliveryTime(undefined, "en")).toBeNull();
	});
});

describe("percentOf", () => {
	it("rounds to whole percents", () => {
		expect(percentOf(2, 3)).toBe(67);
		expect(percentOf(0, 5)).toBe(0);
	});

	it("is null for nothing", () => {
		expect(percentOf(0, 0)).toBeNull();
	});
});
