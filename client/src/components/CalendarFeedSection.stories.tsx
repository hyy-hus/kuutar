import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { HttpResponse, http } from "msw";
import { expect, within } from "storybook/test";
import { CalendarFeedSection } from "./CalendarFeedSection";

const meta = {
	title: "Components/CalendarFeedSection",
	component: CalendarFeedSection,
	beforeEach({ msw }) {
		msw.use(
			http.get("*/calendar/feed", () =>
				HttpResponse.json({ token: "mock-calendar-feed-001" }),
			),
			http.post("*/calendar/feed/reset", () =>
				HttpResponse.json({ token: "mock-calendar-feed-002" }),
			),
		);
	},
} satisfies Meta<typeof CalendarFeedSection>;
export default meta;
type Story = StoryObj<typeof meta>;

/** On Omat tiedot: the link with copy, open-in-app and reset */
export const Default: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const field = await canvas.findByLabelText("Tilauslinkki");
		await expect((field as HTMLInputElement).value).toMatch(
			/\/calendar\/feeds\/mock-calendar-feed-001\.ics$/,
		);
		await expect(
			canvas.getByRole("link", { name: "Avaa kalenterisovelluksessa" }),
		).toHaveAttribute("href", expect.stringMatching(/^webcal:\/\//));
	},
};

/** The feed could not be loaded */
export const LoadFailed: Story = {
	beforeEach({ msw }) {
		msw.use(
			http.get("*/calendar/feed", () =>
				HttpResponse.json({ error: "down" }, { status: 503 }),
			),
		);
	},
};
