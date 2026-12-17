import { describe, expect, it } from "vitest";
import { mockEmail } from "./index";

describe("mockEmail", () => {
	it("spells names in plain ASCII", () => {
		expect(mockEmail("Johannes", "Hämäläinen")).toBe(
			"johannes.hamalainen@example.test",
		);
		expect(mockEmail("Zoë", "O'Brien")).toBe("zoe.obrien@example.test");
	});
});
