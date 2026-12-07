import { describe, expect, it } from "vitest";
import { apiErrorMessage } from "./apiError";

describe("apiErrorMessage", () => {
	it("returns the API's error message", () => {
		expect(apiErrorMessage({ error: "Slot is taken" }, "Fallback")).toBe(
			"Slot is taken",
		);
	});

	it("falls back when the body has no usable message", () => {
		expect(apiErrorMessage(undefined, "Fallback")).toBe("Fallback");
		expect(apiErrorMessage({ message: "Other shape" }, "Fallback")).toBe(
			"Fallback",
		);
		expect(apiErrorMessage({ error: "" }, "Fallback")).toBe("Fallback");
		expect(apiErrorMessage({ error: 42 }, "Fallback")).toBe("Fallback");
	});
});
