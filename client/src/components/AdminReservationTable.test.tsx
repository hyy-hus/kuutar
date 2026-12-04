import { screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReservationWithOccurrences } from "#/hooks/useReservations";
import { makeReservation, resetFixtures } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import { ReservationTable } from "./AdminReservationTable";

const RESOURCE = "res-1";

function row(
	title: string,
	start: string,
	extra: Partial<ReservationWithOccurrences> = {},
): ReservationWithOccurrences {
	const reservation = makeReservation({ title });
	return {
		...reservation,
		...extra,
		occurrences: [
			{
				id: `${title}-occ`,
				reservation_id: reservation.id,
				resource_id: RESOURCE,
				start_time: start,
				end_time: new Date(
					new Date(start).getTime() + 60 * 60 * 1000,
				).toISOString(),
				created_at: start,
			},
		],
	} as ReservationWithOccurrences;
}

function renderTable(rows: ReservationWithOccurrences[]) {
	return renderWithProviders(
		<div className="@container">
			<ReservationTable
				rows={rows}
				resourceMap={new Map([[RESOURCE, "Kristallisali"]])}
				onStatusChange={vi.fn()}
				onMarkPrinted={vi.fn(async () => {})}
				isUpdating={false}
				conflictSource={null}
				onConflictSourceChange={vi.fn()}
				selectable={false}
				groupByDay
			/>
		</div>,
	);
}

beforeEach(() => resetFixtures());

describe("ReservationTable", () => {
	it("puts a day header above the first row of each day", () => {
		renderTable([
			row("Morning meeting", "2026-12-07T08:00:00Z"),
			row("Evening party", "2026-12-07T16:00:00Z"),
			row("Board meeting", "2026-12-08T10:00:00Z"),
		]);
		// The day headers span the columns of the rows below them
		const headers = [...document.querySelectorAll("th[scope=colgroup]")];
		expect(headers.map((h) => h.textContent)).toEqual([
			"Monday 07/12",
			"Tuesday 08/12",
		]);
	});

	it("marks reservations whose contract is printed", () => {
		renderTable([
			row("Printed one", "2026-12-07T08:00:00Z", {
				contract_printed_at: "2026-12-03T10:00:00Z",
			}),
			row("Not printed", "2026-12-07T10:00:00Z"),
		]);
		const printedRow = screen
			.getByRole("link", { name: "Printed one" })
			.closest("tr");
		const otherRow = screen
			.getByRole("link", { name: "Not printed" })
			.closest("tr");
		expect(
			within(printedRow as HTMLElement).getByText("Printed"),
		).toBeVisible();
		expect(within(otherRow as HTMLElement).queryByText("Printed")).toBeNull();
	});

	it("lists one reservation once per occurrence without clashing keys", () => {
		const series = row("Weekly choir", "2026-12-07T15:00:00Z");
		const second = {
			...series,
			occurrences: [
				{
					...series.occurrences[0],
					id: "second-occ",
					start_time: "2026-12-09T15:00:00Z",
					end_time: "2026-12-09T16:00:00Z",
				},
			],
		};
		const error = vi.spyOn(console, "error").mockImplementation(() => {});
		renderTable([series, second]);
		expect(screen.getAllByRole("link", { name: "Weekly choir" })).toHaveLength(
			2,
		);
		expect(
			error.mock.calls.some((c) => String(c[0]).includes("same key")),
		).toBe(false);
		error.mockRestore();
	});

	it("shows a row the viewer cannot decide as read-only", () => {
		renderWithProviders(
			<div className="@container">
				<ReservationTable
					rows={[
						row("Mixed request", "2026-12-07T08:00:00Z", { status: "pending" }),
					]}
					resourceMap={new Map([[RESOURCE, "Kristallisali"]])}
					onStatusChange={vi.fn()}
					onMarkPrinted={vi.fn(async () => {})}
					isUpdating={false}
					conflictSource={null}
					onConflictSourceChange={vi.fn()}
					selectable
					canDecide={() => false}
				/>
			</div>,
		);
		expect(
			screen.getByText("Includes resources you don't moderate"),
		).toBeVisible();
		expect(screen.queryByRole("button", { name: /Approve/ })).toBeNull();
		expect(screen.queryByRole("checkbox")).toBeNull();
	});
});
