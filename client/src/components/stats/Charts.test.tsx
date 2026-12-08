import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { HeatCell } from "#/hooks/useStats";
import { renderWithProviders } from "#/test/render";
import { BarList, BusyHoursHeatmap, ResourceUsageList } from "./Charts";

/** Every weekday × hour, with a booking on Monday 17–19 */
function cells(): HeatCell[] {
	return Array.from({ length: 7 * 24 }, (_, i) => {
		const weekday = Math.floor(i / 24);
		const hour = i % 24;
		const booked = weekday === 0 && (hour === 17 || hour === 18);
		return {
			weekday,
			hour,
			hours: booked ? 1 : 0,
			occupancy: booked ? 0.25 : 0,
		};
	});
}

describe("BusyHoursHeatmap", () => {
	it("shows the whole day by default and trims to booked hours on request", async () => {
		renderWithProviders(<BusyHoursHeatmap cells={cells()} />);
		const table = screen.getByRole("table", {
			name: "Occupancy by weekday and hour",
		});
		const firstRow = () => within(table).getAllByRole("row")[1];
		// Weekday header plus 24 hours
		expect(within(firstRow()).getAllByRole("cell")).toHaveLength(24);

		await userEvent.click(screen.getByRole("button", { name: "Booked hours" }));
		expect(within(firstRow()).getAllByRole("cell")).toHaveLength(2);
		expect(screen.getByText(/busiest hour 25%/)).toBeInTheDocument();
	});
});

describe("ResourceUsageList", () => {
	it("lists hours and occupancy per resource", () => {
		renderWithProviders(
			<ResourceUsageList
				data={[
					{
						resource_id: "a",
						resource_name: "Sauna",
						count: 3,
						hours: 6,
						occupancy: 0.05,
					},
					{
						resource_id: "b",
						resource_name: "Grill",
						count: 0,
						hours: 0,
						occupancy: 0,
					},
				]}
			/>,
		);
		expect(screen.getByText("Sauna")).toBeInTheDocument();
		expect(screen.getByText("3 pcs · 6 h · 5%")).toBeInTheDocument();
		expect(screen.getByText("0 pcs · 0 h · 0%")).toBeInTheDocument();
	});
});

describe("BarList", () => {
	it("collapses long lists behind a show all button", async () => {
		const rows = Array.from({ length: 12 }, (_, i) => ({
			key: String(i),
			label: `Row ${i}`,
			value: 12 - i,
			detail: String(12 - i),
		}));
		renderWithProviders(<BarList rows={rows} />);
		expect(screen.getAllByRole("listitem")).toHaveLength(8);
		await userEvent.click(screen.getByRole("button", { name: "Show all 12" }));
		expect(screen.getAllByRole("listitem")).toHaveLength(12);
	});
});
