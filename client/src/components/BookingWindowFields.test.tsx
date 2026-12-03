import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { BookingWindowFields, WindowSummary } from "./BookingWindowFields";

describe("BookingWindowFields", () => {
	it("starts a rolling window at two weeks when the type is switched", () => {
		const onChange = vi.fn();
		renderWithProviders(
			<BookingWindowFields value={{ type: "none" }} onChange={onChange} />,
		);
		fireEvent.click(screen.getByRole("button", { name: "Rolling" }));
		expect(onChange).toHaveBeenCalledWith({ type: "rolling", days: 14 });
	});

	it("edits the step fields and describes the rule", () => {
		const onChange = vi.fn();
		const steps = {
			type: "steps" as const,
			months: 2,
			open_day: 1,
			open_time: "09:00:00",
		};
		renderWithProviders(
			<BookingWindowFields value={steps} onChange={onChange} />,
		);
		expect(
			screen.getByText(/2 months are open, counting the current month/),
		).toBeVisible();
		fireEvent.change(screen.getByLabelText("Opens on day of month"), {
			target: { value: "15" },
		});
		expect(onChange).toHaveBeenLastCalledWith({ ...steps, open_day: 15 });
		fireEvent.change(screen.getByLabelText("Time"), {
			target: { value: "12:30" },
		});
		expect(onChange).toHaveBeenLastCalledWith({
			...steps,
			open_time: "12:30:00",
		});
	});

	it("offers the default only for resources", () => {
		const { unmount } = renderWithProviders(
			<BookingWindowFields value={{ type: "none" }} onChange={vi.fn()} />,
		);
		expect(screen.queryByRole("button", { name: "Default" })).toBeNull();
		unmount();
		renderWithProviders(
			<BookingWindowFields
				value={{ type: "default" }}
				onChange={vi.fn()}
				allowDefault
				defaultSummary="Follows the system default."
			/>,
		);
		expect(screen.getByRole("button", { name: "Default" })).toBeVisible();
		expect(screen.getByText(/Follows the system default\./)).toBeVisible();
	});
});

describe("WindowSummary", () => {
	it("says how far reservations reach and when the next month opens", () => {
		renderWithProviders(
			<WindowSummary
				state={{
					reservable_before: "2027-01-31T22:00:00Z",
					next_opens_at: "2027-01-01T07:00:00Z",
					next_reservable_before: "2027-02-28T22:00:00Z",
				}}
			/>,
		);
		expect(screen.getByText(/Reservations are open until/)).toHaveTextContent(
			/31.*01.*2027.*February 2027 opens/,
		);
	});

	it("renders nothing without a limit", () => {
		const { container } = renderWithProviders(<WindowSummary state={{}} />);
		expect(container).toBeEmptyDOMElement();
	});
});

describe("BookingWindowFields last date", () => {
	it("picks the last day that can be reserved", () => {
		const onChange = vi.fn();
		renderWithProviders(
			<BookingWindowFields
				value={{ type: "until", date: "2027-07-31" }}
				onChange={onChange}
			/>,
		);
		expect(
			screen.getByText(/Reservations can be made until 31\/07\/2027/),
		).toBeVisible();
		fireEvent.change(screen.getByLabelText("Last day that can be reserved"), {
			target: { value: "2027-06-30" },
		});
		expect(onChange).toHaveBeenCalledWith({
			type: "until",
			date: "2027-06-30",
		});
	});
});
