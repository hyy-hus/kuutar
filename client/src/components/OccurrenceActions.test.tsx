import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { OccurrenceActions } from "./OccurrenceActions";

const occurrence = {
	id: "occ-2",
	start_time: "2026-11-19T16:00:00Z",
	end_time: "2026-11-19T18:00:00Z",
};

function setup(onCancel = vi.fn().mockResolvedValue(undefined)) {
	renderWithProviders(
		<OccurrenceActions
			reservationId="res-1"
			reservationTitle="Choir practice"
			occurrence={occurrence}
			onCancel={onCancel}
		/>,
	);
	return onCancel;
}

describe("OccurrenceActions", () => {
	it("links to the edit form for this date only", () => {
		setup();
		const link = screen.getByRole("link", { name: /Edit the time/ });
		expect(link.getAttribute("href")).toBe(
			"/reservations/edit/res-1?occurrence=occ-2",
		);
	});

	it("cancels this date with the reason given", async () => {
		const user = userEvent.setup();
		const onCancel = setup();

		await user.click(screen.getByRole("button", { name: /Cancel the time/ }));
		const dialog = await screen.findByRole("dialog");
		expect(dialog.textContent).toContain("Choir practice");
		expect(dialog.textContent).toContain("other dates in the series");

		await user.type(screen.getByRole("textbox"), "  Holiday ");
		await user.click(screen.getByRole("button", { name: "Cancel this date" }));

		expect(onCancel).toHaveBeenCalledWith("Holiday");
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("keeps the dialog open and shows why cancelling failed", async () => {
		const user = userEvent.setup();
		setup(vi.fn().mockRejectedValue(new Error("Outside the booking window")));

		await user.click(screen.getByRole("button", { name: /Cancel the time/ }));
		await user.click(
			await screen.findByRole("button", { name: "Cancel this date" }),
		);

		expect((await screen.findByRole("alert")).textContent).toBe(
			"Outside the booking window",
		);
		expect(screen.getByRole("dialog")).toBeTruthy();
	});
});
