import { describe, expect, it } from "vitest";
import { matchSnippet } from "./matchSnippet";

describe("matchSnippet", () => {
	it("returns a short text whole, with the match as written", () => {
		expect(matchSnippet("Contact: Aino Esimerkki", "aino")).toEqual({
			before: "Contact: ",
			match: "Aino",
			after: " Esimerkki",
			clippedStart: false,
			clippedEnd: false,
		});
	});

	it("ignores whitespace around the query", () => {
		expect(matchSnippet("aino@example.test", "  AINO@ ").match).toBe("aino@");
	});

	it("clips a long text around the match at word boundaries", () => {
		const text = `${"alpha ".repeat(20)}Aino Esimerkki ${"omega ".repeat(20)}`;
		const snippet = matchSnippet(text, "aino", 20);
		expect(snippet.match).toBe("Aino");
		expect(snippet.clippedStart).toBe(true);
		expect(snippet.clippedEnd).toBe(true);
		expect(snippet.before.startsWith("alpha")).toBe(true);
		expect(snippet.after.trimEnd().endsWith("omega")).toBe(true);
		expect(snippet.before.length).toBeLessThanOrEqual(20);
	});

	it("cuts mid-word when there is no whitespace", () => {
		const text = `${"x".repeat(100)}aino${"y".repeat(100)}`;
		const snippet = matchSnippet(text, "aino", 10);
		expect(snippet.before).toBe("x".repeat(10));
		expect(snippet.after).toBe("y".repeat(10));
	});

	it("shows the start of the text when the query is not in it", () => {
		const snippet = matchSnippet(
			`{"note":"A\\u00efno"} ${"z ".repeat(100)}`,
			"aïno",
			10,
		);
		expect(snippet.match).toBe("");
		expect(snippet.after.startsWith('{"note"')).toBe(true);
		expect(snippet.clippedEnd).toBe(true);
	});
});
