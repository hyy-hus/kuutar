import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { makeFeedbackStats } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import { FeedbackSection } from "./FeedbackSection";

describe("FeedbackSection", () => {
	it("shows ratings, response rate and what waits for handling", async () => {
		renderWithProviders(
			<FeedbackSection stats={makeFeedbackStats()} bucket="week" />,
		);

		expect(await screen.findByText("3.9 / 5")).toBeInTheDocument();
		expect(screen.getByText("4.3 / 5")).toBeInTheDocument();
		// 18 of 40 asked bookings answered
		expect(screen.getByText("18 answers · 45% answered")).toBeInTheDocument();
		expect(screen.getByText("problems 3 · damage 1")).toBeInTheDocument();

		const link = screen.getByRole("link", { name: "Open bug reports" });
		expect(link).toHaveAttribute("href", "/admin/feedback/bugs");
		expect(
			within(link.closest("li") as HTMLElement).getByText("2"),
		).toBeInTheDocument();
		expect(
			screen.getByRole("link", { name: "Unhandled booking feedback" }),
		).toHaveAttribute("href", "/admin/feedback/reservations");

		expect(
			screen.getByText("3.1 / 5 · 7 answers · 2 problems · 1 damage report"),
		).toBeInTheDocument();
	});

	it("says when nothing came in and when collection is off", async () => {
		const empty = makeFeedbackStats({
			survey_enabled: false,
			booking_feedback_enabled: false,
		});
		empty.bug_reports.received = 0;
		empty.survey = { ...empty.survey, answered: 0, dismissed: 0 };
		empty.bookings = { ...empty.bookings, requested: 0, resources: [] };
		empty.trend = empty.trend.map((p) => ({
			...p,
			bug_reports: 0,
			survey_answers: 0,
			booking_answers: 0,
		}));
		renderWithProviders(<FeedbackSection stats={empty} bucket="week" />);

		expect(
			await screen.findByText("The survey is not on at the moment."),
		).toBeInTheDocument();
		expect(
			screen.getByText(
				"Booking feedback is not being asked for at the moment.",
			),
		).toBeInTheDocument();
		expect(
			screen.getByText("No bug reports in this period."),
		).toBeInTheDocument();
	});
});
