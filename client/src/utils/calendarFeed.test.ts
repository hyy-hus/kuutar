import { describe, expect, it } from "vitest";
import { calendarFeedUrl, webcalUrl } from "./calendarFeed";

describe("calendarFeedUrl", () => {
	it("puts the token under the API's feed path", () => {
		expect(calendarFeedUrl("https://api.example.test", "abc_DEF-1")).toBe(
			"https://api.example.test/calendar/feeds/abc_DEF-1.ics",
		);
	});

	it("ignores trailing slashes and escapes the token", () => {
		expect(calendarFeedUrl("http://127.0.0.1:3000//", "a/b")).toBe(
			"http://127.0.0.1:3000/calendar/feeds/a%2Fb.ics",
		);
	});
});

describe("webcalUrl", () => {
	it("swaps http and https for webcal", () => {
		expect(webcalUrl("https://api.example.test/calendar/feeds/x.ics")).toBe(
			"webcal://api.example.test/calendar/feeds/x.ics",
		);
		expect(webcalUrl("http://127.0.0.1:3000/calendar/feeds/x.ics")).toBe(
			"webcal://127.0.0.1:3000/calendar/feeds/x.ics",
		);
	});

	it("leaves other addresses alone", () => {
		expect(webcalUrl("webcal://a.test/x.ics")).toBe("webcal://a.test/x.ics");
	});
});
