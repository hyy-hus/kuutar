import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { RatingInput } from "./RatingInput";

function Controlled({ onChange }: { onChange: (n: number) => void }) {
	const [value, setValue] = useState<number | null>(null);
	return (
		<RatingInput
			label="How was it?"
			value={value}
			onChange={(n) => {
				setValue(n);
				onChange(n);
			}}
		/>
	);
}

describe("RatingInput", () => {
	it("is a named group of five radios with the scale ends labelled", () => {
		renderWithProviders(<Controlled onChange={() => {}} />);
		const group = screen.getByRole("group", { name: "How was it?" });
		expect(group).toBeInTheDocument();
		expect(screen.getAllByRole("radio")).toHaveLength(5);
		expect(screen.getByRole("radio", { name: "1 – Poor" })).toBeInTheDocument();
		expect(
			screen.getByRole("radio", { name: "5 – Excellent" }),
		).toBeInTheDocument();
	});

	it("picks a rating by click and moves with the arrow keys", async () => {
		const onChange = vi.fn();
		renderWithProviders(<Controlled onChange={onChange} />);
		await userEvent.click(screen.getByRole("radio", { name: "3" }));
		expect(onChange).toHaveBeenLastCalledWith(3);
		expect(screen.getByRole("radio", { name: "3" })).toBeChecked();
		await userEvent.keyboard("{ArrowRight}");
		expect(onChange).toHaveBeenLastCalledWith(4);
	});
});
