import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { AnonymizeResult } from "#/hooks/usePrivacy";
import { renderWithProviders } from "#/test/render";
import { AnonymizeDialog } from "./AnonymizeDialog";

const result: AnonymizeResult = {
	cancelled_bookings: 2,
	own_bookings_cleared: 5,
	other_bookings_cleared: 1,
	sessions_ended: 1,
	outlook_bookings: [{ id: "b1", title: "Hallituksen kokous" }],
};

function setup(onConfirm = vi.fn().mockResolvedValue(result)) {
	renderWithProviders(
		<AnonymizeDialog
			email="aino@example.test"
			name="Aino Esimerkki"
			upcomingCount={2}
			trigger={<button type="button">Open</button>}
			onConfirm={onConfirm}
		/>,
	);
	return onConfirm;
}

describe("AnonymizeDialog", () => {
	it("works only after the email is typed, then shows what was done", async () => {
		const user = userEvent.setup();
		const onConfirm = setup();
		await user.click(screen.getByRole("button", { name: "Open" }));

		const confirm = screen.getByRole("button", { name: "Anonymize for good" });
		expect(confirm).toBeDisabled();
		const field = screen.getByLabelText(/Type the email aino@example.test/);
		await user.type(field, "aino@example");
		expect(confirm).toBeDisabled();
		await user.type(field, ".TEST ");
		expect(confirm).toBeEnabled();

		await user.click(confirm);
		expect(onConfirm).toHaveBeenCalledWith("aino@example.TEST ");
		expect(
			screen.getByText("The person has been anonymized."),
		).toBeInTheDocument();
		expect(
			screen.getByText("Upcoming bookings cancelled: 2"),
		).toBeInTheDocument();
		expect(screen.getByText(/Hallituksen kokous/)).toBeInTheDocument();
	});

	it("shows the API's error and stays open", async () => {
		const user = userEvent.setup();
		setup(vi.fn().mockRejectedValue(new Error("Already anonymized.")));
		await user.click(screen.getByRole("button", { name: "Open" }));
		await user.type(
			screen.getByLabelText(/Type the email/),
			"aino@example.test",
		);
		await user.click(
			screen.getByRole("button", { name: "Anonymize for good" }),
		);
		expect(screen.getByRole("alert")).toHaveTextContent("Already anonymized.");
		expect(
			screen.getByRole("button", { name: "Anonymize for good" }),
		).toBeInTheDocument();
	});
});
