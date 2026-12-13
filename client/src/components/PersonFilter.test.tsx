import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { PersonFilter } from "./PersonFilter";

const search = vi.fn();
vi.mock("#/hooks/usePeople", () => ({
	MIN_PERSON_QUERY: 2,
	usePeopleSearch: (query: string, enabled: boolean) => search(query, enabled),
}));

const maija = {
	id: "00000000-0000-4000-8000-000000000001",
	name: "Maija Meikäläinen",
};

describe("PersonFilter", () => {
	beforeEach(() => {
		search.mockImplementation((query: string) => ({
			people: query.trim().length >= 2 ? [maija] : [],
			isLoading: false,
		}));
	});

	it("searches by name and picks a person", async () => {
		const onChange = vi.fn();
		renderWithProviders(<PersonFilter onChange={onChange} />);
		await userEvent.type(screen.getByLabelText("Booked by"), "m");
		expect(screen.queryByRole("button")).toBeNull();
		await userEvent.type(screen.getByLabelText("Booked by"), "a");
		await userEvent.click(
			screen.getByRole("button", { name: "Maija Meikäläinen" }),
		);
		expect(onChange).toHaveBeenCalledWith(maija.id);
	});

	it("says when nobody matches", async () => {
		search.mockReturnValue({ people: [], isLoading: false });
		renderWithProviders(<PersonFilter onChange={vi.fn()} />);
		await userEvent.type(screen.getByLabelText("Booked by"), "zz");
		expect(
			screen.getByText("No people with bookings you can see."),
		).toBeVisible();
	});

	it("shows the chosen person with a way back to everyone", async () => {
		const onChange = vi.fn();
		renderWithProviders(
			<PersonFilter
				personId={maija.id}
				personName={maija.name}
				onChange={onChange}
			/>,
		);
		expect(screen.getByText("Maija Meikäläinen")).toBeVisible();
		await userEvent.click(
			screen.getByRole("button", { name: "Show everyone's bookings" }),
		);
		expect(onChange).toHaveBeenCalledWith(undefined);
	});
});
