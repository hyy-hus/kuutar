import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, userEvent, within } from "storybook/test";
import { makeAuditEvent, makeAuditPerson } from "#/test/fixtures";
import { AuditEventList } from "./AuditEventList";

const admin = makeAuditPerson({ name: "Ylläpitäjä Esimerkki" });
const member = makeAuditPerson({ name: "Jäsen Esimerkki" });

const meta = {
	title: "Components/AuditEventList",
	component: AuditEventList,
	args: {
		events: [
			makeAuditEvent({
				actor: admin,
				method: "POST",
				route: "/reservations/{id}/cancel",
				target_type: "reservations",
				target_id: "7f1c2a40-0000-4000-8000-000000000001",
				target_label: "Hallituksen kokous",
				fields: ["reason"],
			}),
			makeAuditEvent({
				actor: member,
				impersonator: admin,
				fields: ["default_contact_phone"],
			}),
			makeAuditEvent({
				actor: null,
				method: "POST",
				route: "/auth/login",
				target_type: "users",
				target_id: member.id,
				target_label: member.name,
				status: 401,
				fields: ["email", "password"],
			}),
			makeAuditEvent({
				actor: admin,
				method: "GET",
				route: "/users/{id}",
				target_type: "users",
				target_id: member.id,
				target_label: member.name,
				fields: [],
			}),
			makeAuditEvent({
				actor: {
					id: "00000000-0000-4000-8000-000000000009",
					name: null,
					email: null,
				},
				method: "PUT",
				route: "/email-templates/{key}",
				target_type: "email-templates",
				target_id: "booking_confirmed",
				fields: ["body", "subject"],
			}),
		],
	},
} satisfies Meta<typeof AuditEventList>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Tapahtumaloki rows: a cancellation, an impersonated edit, a failed sign-in, a read and a removed user */
export const Default: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByText("Perui varauksen")).toBeVisible();
		await expect(
			canvas.getByText("Ylläpitäjä Esimerkki käyttäjänä Jäsen Esimerkki"),
		).toBeVisible();
		await expect(canvas.getByText("Epäonnistui (401)")).toBeVisible();
		await expect(canvas.getByText("Poistettu käyttäjä")).toBeVisible();
		await expect(
			canvas.getByRole("link", { name: "Hallituksen kokous" }),
		).toBeVisible();
	},
};

/** A row opens to show the request, field names, IP and browser */
export const Expanded: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByText("Kirjautuminen epäonnistui"));
		await expect(canvas.getByText("email, password")).toBeVisible();
		await expect(canvas.getByText("POST /auth/login → 401")).toBeVisible();
	},
};
