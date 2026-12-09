import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { makeResource } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import type { Availability } from "#/utils/resourceAvailability";
import { FreeNowList } from "./FreeNowList";

const now = new Date(2026, 10, 10, 13, 5); // Tue 10 Nov 2026 13:05
const at = (h: number, m = 0) => new Date(2026, 10, 10, h, m);

const sauna = makeResource({ id: "sauna", name: "Sauna" });
const club = makeResource({ id: "club", name: "Club room" });
const hall = makeResource({ id: "hall", name: "Hall" });
const band = makeResource({ id: "band", name: "Band room", blocks_only: true });

function renderList(
	states: [string, Availability][],
	resources = [sauna, club, hall, band],
) {
	renderWithProviders(
		<FreeNowList
			resources={resources}
			availability={new Map(states)}
			now={now}
		/>,
	);
}

describe("FreeNowList", () => {
	it("lists only the free resources, with how long they stay free", () => {
		renderList([
			["sauna", { kind: "free", until: at(16) }],
			["club", { kind: "busy", until: at(15) }],
			["hall", { kind: "free", until: null }],
			["band", { kind: "freeBlock", start: at(12), until: at(22) }],
		]);
		const rows = screen.getAllByRole("listitem");
		expect(
			rows.map(
				(r) => within(r).getByRole("link", { name: /^(?!Book)/ }).textContent,
			),
		).toEqual(["Sauna", "Hall", "Band room"]);
		expect(screen.getByText("Free until 16:00")).toBeVisible();
		expect(screen.getByText("Free for the rest of the day")).toBeVisible();
		expect(screen.getByText("Free slot until 22:00")).toBeVisible();
		expect(screen.queryByText("Club room")).toBeNull();
		expect(screen.getByText("1 taken right now")).toBeVisible();
	});

	it("opens the booking form from the next quarter hour", () => {
		renderList([["sauna", { kind: "free", until: at(13, 45) }]]);
		const href = screen
			.getByRole("link", { name: "Book now: Sauna" })
			.getAttribute("href");
		const search = decodeURIComponent(href ?? "");
		expect(search).toContain("/reservations/create");
		expect(search).toContain("2026-11-10T13:15");
		expect(search).toContain("2026-11-10T13:45");
		expect(search).toContain("sauna");
	});

	it("offers no button when too little free time is left", () => {
		renderList([["sauna", { kind: "free", until: at(13, 20) }]]);
		expect(screen.getByText("Sauna")).toBeVisible();
		expect(screen.queryByRole("link", { name: /Book now/ })).toBeNull();
	});

	it("leaves out resources the user can't book", () => {
		// Only resources in the availability map are bookable
		renderList([["sauna", { kind: "busy", until: at(15) }]]);
		expect(screen.getByText("No resources are free right now.")).toBeVisible();
		expect(screen.getByText("1 taken right now")).toBeVisible();
	});

	it("shows at most eight rows", () => {
		const many = Array.from({ length: 10 }, (_, i) =>
			makeResource({ id: `r${i}`, name: `Room ${i}` }),
		);
		renderList(
			many.map((r) => [r.id, { kind: "free", until: null }]),
			many,
		);
		expect(screen.getAllByRole("listitem")).toHaveLength(8);
		expect(
			screen.getByRole("link", { name: "Show in calendar" }),
		).toBeVisible();
	});
});
