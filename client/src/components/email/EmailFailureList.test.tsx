import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { makeFailedEmail } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import { EmailFailureList } from "./EmailFailureList";

describe("EmailFailureList", () => {
	it("shows the address, the kind, the server's reply and the links", async () => {
		renderWithProviders(
			<EmailFailureList
				failures={[makeFailedEmail({ user_name: "Aino Esimerkki" })]}
			/>,
		);
		expect(await screen.findByText("vanha.osoite@example.test")).toBeTruthy();
		expect(screen.getByText("copy to the contact person")).toBeTruthy();
		expect(screen.getByText(/Booking confirmed/)).toBeTruthy();
		expect(screen.getByText(/No such user/)).toBeTruthy();
		expect(screen.getByRole("link", { name: "Aino Esimerkki" })).toBeTruthy();
		expect(screen.getByRole("link", { name: "Open booking" })).toBeTruthy();
	});
});
