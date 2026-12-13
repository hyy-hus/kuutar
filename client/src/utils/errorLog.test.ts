import { beforeEach, describe, expect, it } from "vitest";
import {
	clearErrorLog,
	MAX_ENTRIES,
	recentErrors,
	recordApiError,
	recordScriptError,
} from "./errorLog";

const now = new Date("2026-12-13T10:00:00Z");

describe("errorLog", () => {
	beforeEach(() => clearErrorLog());

	it("records failed API calls by path template", () => {
		recordApiError("post", "/reservations/{id}?x=1", 500, now);
		expect(recentErrors()).toEqual([
			{
				kind: "api",
				method: "POST",
				path: "/reservations/{id}",
				status: 500,
				at: "2026-12-13T10:00:00.000Z",
			},
		]);
	});

	it("keeps only the latest entries", () => {
		for (let i = 0; i < MAX_ENTRIES + 3; i++) {
			recordApiError("GET", `/p${i}`, 404, now);
		}
		const log = recentErrors();
		expect(log).toHaveLength(MAX_ENTRIES);
		expect(log[0]).toMatchObject({ path: "/p3" });
		expect(log.at(-1)).toMatchObject({ path: `/p${MAX_ENTRIES + 2}` });
	});

	it("shortens script errors", () => {
		const error = new Error("x".repeat(1000));
		error.stack = Array.from({ length: 20 }, (_, i) => `line ${i}`).join("\n");
		recordScriptError(error, now);
		recordScriptError("plain message", now);
		recordScriptError({ odd: true }, now);
		const [first, second, third] = recentErrors();
		expect(first.kind === "script" && first.message.length).toBe(300);
		expect(first.kind === "script" && first.stack?.split("\n")).toHaveLength(5);
		expect(second).toMatchObject({ message: "plain message" });
		expect(second).not.toHaveProperty("stack");
		expect(third).toMatchObject({ message: "[object Object]" });
	});

	it("returns a copy", () => {
		recordApiError("GET", "/news", 500, now);
		recentErrors().pop();
		expect(recentErrors()).toHaveLength(1);
	});
});
