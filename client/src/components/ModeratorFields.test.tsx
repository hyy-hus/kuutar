import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "#/test/render";
import { ModeratorFields } from "./ModeratorFields";

vi.mock("#/hooks/useUsers", () => ({
	useUsers: () => ({
		isLoading: false,
		data: [
			{
				id: "u1",
				name: "Aino Esimerkki",
				email: "aino@example.test",
				role: "user",
			},
			{
				id: "u2",
				name: "Dev Admin",
				email: "admin@example.test",
				role: "admin",
			},
		],
	}),
}));
vi.mock("#/hooks/useGroups", () => ({
	useGroups: () => ({
		isLoading: false,
		data: [{ id: "g1", name: "Juhlatoimikunta" }],
	}),
}));

describe("ModeratorFields", () => {
	it("offers ordinary users and groups, and reports the choice", () => {
		const onChange = vi.fn();
		renderWithProviders(
			<ModeratorFields
				value={{ userIds: [], groupIds: [] }}
				onChange={onChange}
			/>,
		);
		// Admins decide everything already, so they are not offered
		expect(screen.queryByText(/Dev Admin/)).toBeNull();
		fireEvent.click(
			screen.getByLabelText("Aino Esimerkki (aino@example.test)"),
		);
		expect(onChange).toHaveBeenCalledWith({ userIds: ["u1"], groupIds: [] });
		fireEvent.click(screen.getByLabelText("Juhlatoimikunta"));
		expect(onChange).toHaveBeenLastCalledWith({
			userIds: [],
			groupIds: ["g1"],
		});
	});

	it("shows the collection's moderators", () => {
		renderWithProviders(
			<ModeratorFields
				value={{ userIds: [], groupIds: [] }}
				onChange={vi.fn()}
				inherited={{ userIds: ["u1"], groupIds: ["g1"] }}
			/>,
		);
		expect(
			screen.getByText(
				"Collection moderators: Aino Esimerkki (aino@example.test), Juhlatoimikunta",
			),
		).toBeVisible();
	});
});
