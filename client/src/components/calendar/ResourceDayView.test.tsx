import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import type { CalendarEvent } from "#/utils/calendarUtils";
import { ResourceDayView } from "./ResourceDayView";

const day = new Date(2026, 10, 10); // Tuesday 10 Nov 2026
const resources = [
	{ id: "r1", name: "Sauna", color: "sky" },
	{ id: "r2", name: "Club room", color: "violet" },
];

function event(
	overrides: Partial<CalendarEvent> & { id: string },
): CalendarEvent {
	return {
		title: "Board meeting",
		start: new Date(2026, 10, 10, 17, 0),
		end: new Date(2026, 10, 10, 19, 0),
		resourceId: "r1",
		status: "confirmed",
		...overrides,
	};
}

function renderView(
	props: Partial<Parameters<typeof ResourceDayView>[0]> = {},
) {
	const onSlot = vi.fn();
	renderWithProviders(
		<ResourceDayView
			day={day}
			resources={resources}
			hourHeightRem={5}
			events={[]}
			canBook={() => true}
			onSlot={onSlot}
			{...props}
		/>,
	);
	return onSlot;
}

describe("ResourceDayView", () => {
	it("gives every resource a lane, even without bookings", () => {
		renderView();
		expect(screen.getByRole("link", { name: "Sauna" })).toHaveAttribute(
			"href",
			"/resources/r1",
		);
		expect(screen.getByRole("link", { name: "Club room" })).toBeVisible();
	});

	it("draws each event in its own resource's lane", () => {
		renderView({
			events: [
				event({ id: "a", title: "Sauna evening" }),
				event({ id: "b", resourceId: "r2", title: "Board meeting" }),
			],
		});
		expect(screen.getByText("Sauna evening")).toBeVisible();
		expect(screen.getByText("Board meeting")).toBeVisible();
	});

	it("books the double-clicked hour for that lane's resource", () => {
		const onSlot = renderView();
		fireEvent.doubleClick(
			screen.getByRole("button", {
				name: "New booking: Club room, 10/11/2026, 10:00",
			}),
		);
		expect(onSlot).toHaveBeenCalledWith(
			"r2",
			"2026-11-10T10:00",
			"2026-11-10T11:00",
		);
	});

	it("has no booking cells in a lane the user can't book", () => {
		renderView({ canBook: (id) => id !== "r1" });
		expect(
			screen.queryAllByRole("button", { name: /New booking: Sauna/ }),
		).toHaveLength(0);
		expect(
			screen.getAllByRole("button", { name: /New booking: Club room/ }),
		).toHaveLength(24);
	});
});
