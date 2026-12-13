import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { FeedbackRequest } from "#/hooks/useFeedback";
import { renderWithProviders } from "#/test/render";
import { BookingFeedbackCard } from "./BookingFeedbackCard";

const request: FeedbackRequest = {
	id: "00000000-0000-4000-8000-000000000001",
	reservation_id: "00000000-0000-4000-8000-000000000002",
	title: "Board games night",
	start_time: "2026-12-12T16:00:00Z",
	end_time: "2026-12-12T19:00:00Z",
	resources: [
		{ id: "00000000-0000-4000-8000-00000000000a", name: "Club room" },
		{ id: "00000000-0000-4000-8000-00000000000b", name: "Kitchen" },
	],
	answered: false,
	dismissed: false,
};

function setup(onSubmit = vi.fn().mockResolvedValue(undefined)) {
	const onDismiss = vi.fn();
	renderWithProviders(
		<BookingFeedbackCard
			request={request}
			onSubmit={onSubmit}
			onDismiss={onDismiss}
		/>,
	);
	return { onSubmit, onDismiss };
}

describe("BookingFeedbackCard", () => {
	it("names the booking and asks only for a rating at first", async () => {
		setup();
		expect(
			screen.getByRole("heading", {
				name: "How did your booking Board games night go?",
			}),
		).toBeVisible();
		expect(screen.getByText(/Club room, Kitchen/)).toBeVisible();
		expect(screen.queryByLabelText("How many people attended?")).toBeNull();
		await userEvent.click(screen.getByRole("radio", { name: "4" }));
		expect(screen.getByLabelText("How many people attended?")).toBeVisible();
	});

	it("asks for details only after a yes, and sends them", async () => {
		const { onSubmit } = setup();
		await userEvent.click(screen.getByRole("radio", { name: "2" }));
		await userEvent.type(
			screen.getByLabelText("How many people attended?"),
			"14",
		);
		expect(screen.queryByLabelText("What problems?")).toBeNull();
		const issues = screen.getByRole("group", {
			name: "Were there problems with the space or equipment?",
		});
		await userEvent.click(
			issues.querySelector("input[type=radio]") as HTMLElement,
		);
		await userEvent.click(screen.getByRole("checkbox", { name: "Kitchen" }));
		await userEvent.type(
			screen.getByLabelText("What problems?"),
			" Dishwasher broken ",
		);
		const damage = screen.getByRole("group", { name: "Did anything break?" });
		await userEvent.click(
			damage.querySelectorAll("input[type=radio]")[1] as HTMLElement,
		);
		expect(screen.queryByLabelText("What broke?")).toBeNull();
		await userEvent.click(screen.getByRole("button", { name: "Send answer" }));
		expect(onSubmit).toHaveBeenCalledWith({
			rating: 2,
			attendee_count: 14,
			had_issues: true,
			issue_description: "Dishwasher broken",
			issue_resource_ids: ["00000000-0000-4000-8000-00000000000b"],
			had_damage: false,
			damage_description: null,
			comments: null,
		});
		expect(
			await screen.findByText(
				"Thank you! The administrators can see the problems you reported.",
			),
		).toBeVisible();
	});

	it("can be skipped, and shows a failed send", async () => {
		const { onDismiss } = setup(
			vi.fn().mockRejectedValue(new Error("Could not send the answer.")),
		);
		await userEvent.click(screen.getByRole("radio", { name: "5 – Excellent" }));
		await userEvent.click(screen.getByRole("button", { name: "Send answer" }));
		expect(await screen.findByRole("alert")).toHaveTextContent(
			"Could not send the answer.",
		);
		await userEvent.click(
			screen.getByRole("button", { name: "Skip, no feedback" }),
		);
		expect(onDismiss).toHaveBeenCalled();
	});
});
