import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { CalendarDisplayMenu } from "./CalendarDisplayMenu";

describe("CalendarDisplayMenu", () => {
	it("opens labelled settings for row height and overlapping bookings", () => {
		const onHourHeightChange = vi.fn();
		const onGroupByChange = vi.fn();
		renderWithProviders(
			<CalendarDisplayMenu
				hourHeight={5}
				onHourHeightChange={onHourHeightChange}
				groupBy="resource"
				onGroupByChange={onGroupByChange}
			/>,
		);
		fireEvent.click(screen.getByRole("button", { name: "View settings" }));

		const height = screen.getByRole("group", { name: "Hour row height" });
		expect(
			within(height).getByRole("button", { name: "Normal" }),
		).toHaveAttribute("aria-pressed", "true");
		fireEvent.click(within(height).getByRole("button", { name: "Compact" }));
		expect(onHourHeightChange).toHaveBeenCalledWith(3);

		const order = screen.getByRole("group", {
			name: "Overlapping bookings side by side",
		});
		fireEvent.click(within(order).getByRole("button", { name: "By booker" }));
		expect(onGroupByChange).toHaveBeenCalledWith("booker");
	});

	it("leaves out the overlap setting where it doesn't apply", () => {
		renderWithProviders(
			<CalendarDisplayMenu
				hourHeight={3}
				onHourHeightChange={() => {}}
				defaultOpen
			/>,
		);
		expect(
			screen.getByRole("group", { name: "Hour row height" }),
		).toBeVisible();
		expect(
			screen.queryByRole("group", {
				name: "Overlapping bookings side by side",
			}),
		).toBeNull();
	});
});
