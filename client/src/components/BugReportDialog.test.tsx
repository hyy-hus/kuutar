import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import type { BugReportContext } from "#/utils/bugReport";
import { BugReportDialog } from "./BugReportDialog";

const context: BugReportContext = {
	href: "/reservations/create",
	previousHref: "/calendar",
	title: "Kuutar",
	locale: "en",
	theme: "light",
	viewport: "1440x900",
	pixelRatio: 1,
	online: true,
	clientVersion: "0.9.0",
	clientCommit: null,
	serverVersion: "0.9.0",
	recentErrors: [],
};

function setup(
	email: string | null,
	onSubmit = vi.fn().mockResolvedValue(undefined),
) {
	renderWithProviders(
		<BugReportDialog
			open
			onOpenChange={() => {}}
			email={email}
			context={context}
			onSubmit={onSubmit}
		/>,
	);
	return onSubmit;
}

describe("BugReportDialog", () => {
	it("pre-fills the signed-in user's email for a reply and sends the report", async () => {
		const onSubmit = setup("test.user@example.test");
		await userEvent.type(
			screen.getByLabelText(/What happened/),
			"  The save button does nothing  ",
		);
		await userEvent.click(screen.getByLabelText("I'd like a reply"));
		expect(screen.getByLabelText(/Email for the reply/)).toHaveValue(
			"test.user@example.test",
		);
		await userEvent.click(screen.getByRole("button", { name: "Send report" }));
		expect(onSubmit).toHaveBeenCalledWith({
			message: "The save button does nothing",
			wants_reply: true,
			reply_email: "test.user@example.test",
		});
		expect(
			await screen.findByText(
				"Thanks for the report! We will reply to test.user@example.test.",
			),
		).toBeVisible();
	});

	it("asks guests for a reply address and requires a message", async () => {
		const onSubmit = setup(null);
		await userEvent.click(screen.getByRole("button", { name: "Send report" }));
		expect(screen.getByText("Briefly describe what happened.")).toBeVisible();

		await userEvent.type(screen.getByLabelText(/What happened/), "Login fails");
		await userEvent.click(screen.getByLabelText("I'd like a reply"));
		expect(screen.getByLabelText(/Email for the reply/)).toHaveValue("");
		await userEvent.click(screen.getByRole("button", { name: "Send report" }));
		expect(screen.getByText("Enter a valid email address.")).toBeVisible();
		expect(onSubmit).not.toHaveBeenCalled();

		await userEvent.type(
			screen.getByLabelText(/Email for the reply/),
			"guest@example.test",
		);
		await userEvent.click(screen.getByRole("button", { name: "Send report" }));
		expect(onSubmit).toHaveBeenCalledWith({
			message: "Login fails",
			wants_reply: true,
			reply_email: "guest@example.test",
		});
	});

	it("shows what is sent along, and keeps the draft when sending fails", async () => {
		const onSubmit = setup(
			null,
			vi.fn().mockRejectedValue(new Error("Could not send the report.")),
		);
		expect(screen.getByText("/reservations/create")).toBeInTheDocument();
		expect(screen.getByText("/calendar")).toBeInTheDocument();

		await userEvent.type(screen.getByLabelText(/What happened/), "Broken");
		await userEvent.click(screen.getByRole("button", { name: "Send report" }));
		expect(onSubmit).toHaveBeenCalledWith({
			message: "Broken",
			wants_reply: false,
			reply_email: null,
		});
		expect(await screen.findByRole("alert")).toHaveTextContent(
			"Could not send the report.",
		);
		expect(screen.getByLabelText(/What happened/)).toHaveValue("Broken");
	});
});
