import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { SurveyCard } from "./SurveyCard";

function setup(onSubmit = vi.fn().mockResolvedValue(undefined)) {
	const onDismiss = vi.fn();
	renderWithProviders(<SurveyCard onSubmit={onSubmit} onDismiss={onDismiss} />);
	return { onSubmit, onDismiss };
}

describe("SurveyCard", () => {
	it("asks only for a rating until one is picked", async () => {
		setup();
		expect(
			screen.getByRole("heading", {
				name: "What do you think of the booking system?",
			}),
		).toBeVisible();
		expect(screen.queryByLabelText("Feedback (optional)")).toBeNull();
		expect(screen.queryByRole("button", { name: "Send answer" })).toBeNull();
		await userEvent.click(screen.getByRole("radio", { name: "4" }));
		expect(screen.getByLabelText("Feedback (optional)")).toBeVisible();
	});

	it("sends the rating with trimmed text and thanks the user", async () => {
		const { onSubmit } = setup();
		await userEvent.click(screen.getByRole("radio", { name: "5 – Excellent" }));
		await userEvent.type(
			screen.getByLabelText("Feedback (optional)"),
			"  Quick to use  ",
		);
		await userEvent.click(screen.getByRole("button", { name: "Send answer" }));
		expect(onSubmit).toHaveBeenCalledWith({
			rating: 5,
			feedback: "Quick to use",
			suggestions: null,
		});
		expect(await screen.findByText("Thanks for your feedback!")).toBeVisible();
		expect(
			screen.queryByRole("button", { name: "Not now, thanks" }),
		).toBeNull();
	});

	it("can be dismissed, and shows a failed send", async () => {
		const { onDismiss } = setup(
			vi.fn().mockRejectedValue(new Error("Could not send the answer.")),
		);
		await userEvent.click(screen.getByRole("radio", { name: "2" }));
		await userEvent.click(screen.getByRole("button", { name: "Send answer" }));
		expect(await screen.findByRole("alert")).toHaveTextContent(
			"Could not send the answer.",
		);
		await userEvent.click(
			screen.getByRole("button", { name: "Not now, thanks" }),
		);
		expect(onDismiss).toHaveBeenCalled();
	});
});
