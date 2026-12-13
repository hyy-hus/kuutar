import { beforeEach, describe, expect, it } from "vitest";
import { buildBugReportContext } from "./bugReport";
import { clearErrorLog, recordApiError } from "./errorLog";

const env = (dark: boolean) => ({
	document: {
		title: "Varaukset – Kuutar",
		documentElement: {
			classList: { contains: (c: string) => dark && c === "dark" },
		} as unknown as HTMLElement,
	},
	window: { innerWidth: 390, innerHeight: 844, devicePixelRatio: 3 },
	navigator: { onLine: true },
});

describe("buildBugReportContext", () => {
	beforeEach(() => clearErrorLog());

	it("collects the page, environment and recent errors", () => {
		recordApiError("POST", "/reservations", 500);
		const ctx = buildBugReportContext(
			{
				href: "/reservations?mine=1",
				previousHref: "/calendar",
				locale: "sv",
				serverVersion: "0.9.0",
			},
			env(true),
		);
		expect(ctx).toMatchObject({
			href: "/reservations?mine=1",
			previousHref: "/calendar",
			title: "Varaukset – Kuutar",
			locale: "sv",
			theme: "dark",
			viewport: "390x844",
			pixelRatio: 3,
			online: true,
			serverVersion: "0.9.0",
		});
		expect(ctx.clientVersion).toMatch(/^\d+\.\d+\.\d+$/);
		expect(ctx.recentErrors).toHaveLength(1);
	});

	it("drops a previous page that is the same page", () => {
		const ctx = buildBugReportContext(
			{ href: "/", previousHref: "/", locale: "fi", serverVersion: null },
			env(false),
		);
		expect(ctx.previousHref).toBeNull();
		expect(ctx.theme).toBe("light");
	});
});
