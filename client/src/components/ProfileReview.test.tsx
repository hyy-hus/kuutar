import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { makeMe } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import { ProfileReview } from "./ProfileReview";

const { responses, patch, post } = vi.hoisted(() => ({
	responses: {} as Record<string, unknown>,
	patch: vi.fn(),
	post: vi.fn(),
}));
const ok = (data: unknown) => ({
	data,
	error: undefined,
	response: new Response(null, { status: 200 }),
});
vi.mock("#/api/client", () => ({
	api: {
		GET: vi.fn(async (path: string) =>
			path in responses
				? ok(responses[path])
				: {
						data: undefined,
						error: {},
						response: new Response(null, { status: 503 }),
					},
		),
		PATCH: patch,
		POST: post,
	},
	openAuthDialog: vi.fn(),
}));

beforeEach(() => {
	localStorage.setItem("refresh_token", "test-refresh-token");
	responses["/users/me"] = makeMe({
		name: "Aino Esimerkki",
		email: "aino@example.test",
		group_ids: ["g1"],
		default_contact_phone: "+358 40 555 0101",
		profile_reviewed_at: "2025-11-02T10:00:00Z",
		profile_review_due: true,
	});
	responses["/groups"] = [
		{ id: "g1", name: "Party committee" },
		{ id: "g2", name: "Staff" },
	];
	patch.mockImplementation(
		async (_path: string, { body }: { body: Record<string, unknown> }) =>
			ok({
				...(responses["/users/me"] as object),
				...body,
				profile_review_due: false,
			}),
	);
	post.mockResolvedValue(ok(undefined));
});

afterEach(() => {
	for (const key of Object.keys(responses)) delete responses[key];
	localStorage.clear();
	vi.clearAllMocks();
});

describe("ProfileReview", () => {
	it("shows the user's details, groups and last check", async () => {
		renderWithProviders(<ProfileReview />);
		expect(
			await screen.findByRole("heading", { name: "Check your details" }),
		).toBeVisible();
		expect(screen.getByLabelText("Name")).toHaveValue("Aino Esimerkki");
		expect(screen.getByLabelText("Phone number")).toHaveValue(
			"+358 40 555 0101",
		);
		expect(await screen.findByText("Party committee")).toBeVisible();
		expect(screen.queryByText("Staff")).toBeNull();
		expect(screen.getByText(/You last checked your details on/)).toBeVisible();
		// No password change here
		expect(screen.queryByLabelText(/password/i)).toBeNull();
	});

	it("saves the details, corrected or not, when confirmed", async () => {
		const user = userEvent.setup();
		renderWithProviders(<ProfileReview />);
		const phone = await screen.findByLabelText("Phone number");
		await user.clear(phone);
		await user.type(phone, "+358 40 555 0199");
		await user.click(screen.getByRole("button", { name: "Confirm details" }));

		expect(patch).toHaveBeenCalledWith(
			"/users/me",
			expect.objectContaining({
				body: expect.objectContaining({
					name: "Aino Esimerkki",
					email: "aino@example.test",
					default_contact_phone: "+358 40 555 0199",
				}),
			}),
		);
		expect(await screen.findByText("Changes saved.")).toBeVisible();
	});

	it("lets the user sign out instead", async () => {
		const user = userEvent.setup();
		renderWithProviders(<ProfileReview />);
		await user.click(await screen.findByRole("button", { name: "Sign out" }));
		expect(post).toHaveBeenCalledWith("/auth/logout", expect.anything());
		expect(patch).not.toHaveBeenCalled();
	});

	it("explains a blocked address and tries it again once confirmed", async () => {
		responses["/users/me"] = makeMe({
			email: "aino@example.test",
			profile_review_due: false,
			email_problem: {
				reason: "mailbox_not_found",
				since: "2026-11-10T09:00:00Z",
			},
		});
		patch.mockImplementation(
			async (_path: string, { body }: { body: Record<string, unknown> }) =>
				ok({
					...(responses["/users/me"] as object),
					...body,
					email_problem: null,
				}),
		);
		renderWithProviders(<ProfileReview />);
		expect(await screen.findByRole("alert")).toHaveTextContent(
			"aino@example.test",
		);
		await userEvent.click(
			screen.getByRole("button", { name: "Confirm details" }),
		);
		expect(patch).toHaveBeenCalled();
		expect(await screen.findByText("Changes saved.")).toBeVisible();
	});

	it("saves the optional emails the user turns off", async () => {
		const user = userEvent.setup();
		renderWithProviders(<ProfileReview />);
		await user.click(
			await screen.findByRole("checkbox", { name: /^Feedback requests/ }),
		);
		await user.click(screen.getByRole("button", { name: "Confirm details" }));
		await waitFor(() =>
			expect(patch).toHaveBeenCalledWith(
				"/users/me",
				expect.objectContaining({
					body: expect.objectContaining({
						email_reminders: true,
						email_feedback_requests: false,
						email_contact_copies: true,
					}),
				}),
			),
		);
	});
});
