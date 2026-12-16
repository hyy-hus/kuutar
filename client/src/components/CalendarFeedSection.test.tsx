import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { CalendarFeedSection } from "./CalendarFeedSection";

const { get, post } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn() }));
const ok = (data: unknown) => ({
	data,
	error: undefined,
	response: new Response(null, { status: 200 }),
});
vi.mock("#/api/client", () => ({
	api: { GET: get, POST: post },
	apiBaseUrl: "https://api.example.test",
	openAuthDialog: vi.fn(),
}));

beforeEach(() => {
	get.mockResolvedValue(ok({ token: "first-token" }));
	post.mockResolvedValue(ok({ token: "second-token" }));
});

afterEach(() => {
	vi.unstubAllGlobals();
	vi.restoreAllMocks();
	vi.clearAllMocks();
});

describe("CalendarFeedSection", () => {
	it("shows the feed link and a webcal link to open it", async () => {
		renderWithProviders(<CalendarFeedSection />);
		expect(await screen.findByLabelText("Subscription link")).toHaveValue(
			"https://api.example.test/calendar/feeds/first-token.ics",
		);
		expect(
			screen.getByRole("link", { name: "Open in calendar app" }),
		).toHaveAttribute(
			"href",
			"webcal://api.example.test/calendar/feeds/first-token.ics",
		);
	});

	it("copies the link", async () => {
		const user = userEvent.setup();
		const writeText = vi
			.spyOn(navigator.clipboard, "writeText")
			.mockResolvedValue();
		renderWithProviders(<CalendarFeedSection />);
		await user.click(await screen.findByRole("button", { name: "Copy link" }));
		expect(writeText).toHaveBeenCalledWith(
			"https://api.example.test/calendar/feeds/first-token.ics",
		);
		expect(await screen.findByRole("button", { name: "Copied" })).toBeVisible();
	});

	it("creates a new link only after the user confirms", async () => {
		const user = userEvent.setup();
		const confirm = vi.fn(() => false);
		vi.stubGlobal("confirm", confirm);
		renderWithProviders(<CalendarFeedSection />);
		const reset = await screen.findByRole("button", {
			name: "Create a new link",
		});

		await user.click(reset);
		expect(post).not.toHaveBeenCalled();

		confirm.mockReturnValue(true);
		await user.click(reset);
		expect(post).toHaveBeenCalledWith("/calendar/feed/reset");
		expect(await screen.findByLabelText("Subscription link")).toHaveValue(
			"https://api.example.test/calendar/feeds/second-token.ics",
		);
	});
});
