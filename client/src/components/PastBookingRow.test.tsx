import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { FeedbackRequest } from "#/hooks/useFeedback";
import type { PastBooking } from "#/hooks/useReservations";
import { renderWithProviders } from "#/test/render";
import { PastBookingRow } from "./PastBookingRow";

const resources = [
	{ id: "00000000-0000-4000-8000-00000000000a", name: "Sauna" },
];
const booking = (feedback: PastBooking["feedback"]): PastBooking => ({
	reservation_id: "00000000-0000-4000-8000-000000000002",
	title: "Sauna night",
	start_time: "2026-12-05T16:00:00Z",
	end_time: "2026-12-05T19:00:00Z",
	resources,
	feedback,
});
const request = (answer: FeedbackRequest["answer"]): FeedbackRequest => ({
	id: "00000000-0000-4000-8000-000000000001",
	reservation_id: "00000000-0000-4000-8000-000000000002",
	title: "Sauna night",
	start_time: "2026-12-05T16:00:00Z",
	end_time: "2026-12-05T19:00:00Z",
	resources,
	answered: Boolean(answer),
	dismissed: false,
	answer,
});

function setup(
	item: PastBooking,
	props: { expanded?: boolean; request?: FeedbackRequest } = {},
) {
	const onToggle = vi.fn();
	const onSubmit = vi.fn().mockResolvedValue(undefined);
	renderWithProviders(
		<ul>
			<PastBookingRow
				booking={item}
				expanded={props.expanded ?? false}
				onToggle={onToggle}
				request={props.request}
				onSubmit={onSubmit}
			/>
		</ul>,
	);
	return { onToggle, onSubmit };
}

describe("PastBookingRow", () => {
	it("shows a booking that was never asked about without feedback controls", () => {
		setup(booking(null));
		expect(screen.getByRole("link", { name: "Sauna night" })).toBeVisible();
		expect(screen.getByText(/Sauna$/)).toBeVisible();
		expect(screen.queryByRole("button")).toBeNull();
	});

	it("offers an open request for answering and shows the form", async () => {
		const open = booking({
			id: "00000000-0000-4000-8000-000000000001",
			state: "open",
		});
		const { onToggle } = setup(open);
		expect(screen.getByText("Awaiting feedback")).toBeVisible();
		await userEvent.click(
			screen.getByRole("button", { name: "Give feedback" }),
		);
		expect(onToggle).toHaveBeenCalled();
	});

	it("opens the form for a skipped request", () => {
		setup(
			booking({
				id: "00000000-0000-4000-8000-000000000001",
				state: "dismissed",
			}),
			{ expanded: true, request: request(null) },
		);
		expect(
			screen.getByRole("heading", {
				name: "How did your booking Sauna night go?",
			}),
		).toBeVisible();
	});

	it("shows the user's own answer", () => {
		setup(
			booking({
				id: "00000000-0000-4000-8000-000000000001",
				state: "answered",
				rating: 3,
			}),
			{
				expanded: true,
				request: request({
					answered_at: "2026-12-06T08:00:00Z",
					rating: 3,
					attendee_count: 6,
					had_issues: true,
					issue_description: "The stove did not heat up",
					issue_resource_ids: [],
					had_damage: false,
					comments: null,
				}),
			},
		);
		expect(screen.getAllByText("Rating 3")).toHaveLength(2);
		expect(screen.getByText("The stove did not heat up")).toBeVisible();
		expect(screen.getByText("6 attendees")).toBeVisible();
		expect(
			screen.getByRole("button", { name: "Show your answer" }),
		).toHaveAttribute("aria-expanded", "true");
	});
});
