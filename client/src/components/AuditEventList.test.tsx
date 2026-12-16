import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { makeAuditEvent, makeAuditPerson } from "#/test/fixtures";
import { renderWithProviders } from "#/test/render";
import { AuditEventList } from "./AuditEventList";

describe("AuditEventList", () => {
	it("describes who did what, and failures", async () => {
		const admin = makeAuditPerson({ name: "Ada Admin" });
		const member = makeAuditPerson({ name: "Mia Member" });
		renderWithProviders(
			<AuditEventList
				events={[
					makeAuditEvent({ actor: member, impersonator: admin }),
					makeAuditEvent({
						actor: null,
						method: "POST",
						route: "/auth/login",
						status: 401,
						target_id: member.id,
						target_label: "Mia Member",
						fields: ["email", "password"],
					}),
					makeAuditEvent({
						actor: admin,
						method: "POST",
						route: "/brand-new/thing",
						fields: [],
					}),
				]}
			/>,
		);

		expect(await screen.findByText("Ada Admin as Mia Member")).toBeTruthy();
		expect(screen.getByText("Edited their own details")).toBeTruthy();
		expect(screen.getByText("Sign-in failed")).toBeTruthy();
		expect(screen.getByText("Failed (401)")).toBeTruthy();
		expect(screen.getByRole("link", { name: "Mia Member" })).toBeTruthy();
		// Unknown routes fall back to the method and route
		expect(screen.getByText("POST /brand-new/thing")).toBeTruthy();
		// Field names only; no values exist to show
		expect(screen.getByText("email, password")).toBeTruthy();
	});
});
