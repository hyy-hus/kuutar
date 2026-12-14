import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { makeFeedbackStats } from "#/test/fixtures";
import { FeedbackSection } from "./FeedbackSection";

const meta = {
	title: "Stats/FeedbackSection",
	component: FeedbackSection,
	args: { stats: makeFeedbackStats(), bucket: "week" },
} satisfies Meta<typeof FeedbackSection>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** Nothing collected yet: both switches off, no answers or reports */
export const Empty: Story = {
	args: {
		stats: (() => {
			const s = makeFeedbackStats({
				survey_enabled: false,
				booking_feedback_enabled: false,
			});
			return {
				...s,
				bug_reports: { ...s.bug_reports, received: 0, handled: 0 },
				survey: { ...s.survey, answered: 0, dismissed: 0 },
				bookings: { ...s.bookings, requested: 0, answered: 0, resources: [] },
				trend: s.trend.map((p) => ({
					...p,
					bug_reports: 0,
					survey_answers: 0,
					booking_answers: 0,
					survey_average: null,
					booking_average: null,
				})),
			};
		})(),
	},
};
