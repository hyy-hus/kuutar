import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, within } from "storybook/test";
import { makeDeliveryCounts } from "#/test/fixtures";
import { DeliveryTable } from "./DeliveryTable";

const meta = {
	title: "Components/Email/DeliveryTable",
	component: DeliveryTable,
	args: {
		caption: "Toimitus viestityypeittäin",
		firstColumn: "Viesti",
		rows: [
			{
				key: "sign_in_code",
				label: "Kirjautumiskoodi",
				counts: makeDeliveryCounts({
					sent: 64,
					delivered: 63,
					failed: 0,
					pending: 1,
					unknown: 0,
					slow: 2,
					median_seconds: 6,
				}),
			},
			{
				key: "reservation_confirmed",
				label: "Varaus vahvistettu",
				counts: makeDeliveryCounts({
					sent: 30,
					delivered: 27,
					failed: 2,
					pending: 1,
					unknown: 0,
					slow: 1,
					median_seconds: 11,
				}),
			},
		],
	},
} satisfies Meta<typeof DeliveryTable>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ByKind: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const row = canvas.getByRole("row", { name: /Varaus vahvistettu/ });
		await expect(row).toHaveTextContent("27(90 %)");
	},
};

export const SlowDomain: Story = {
	args: {
		caption: "Ongelmalliset verkkotunnukset",
		firstColumn: "Verkkotunnus",
		rows: [
			{
				key: "hidas.example.test",
				label: "hidas.example.test",
				counts: makeDeliveryCounts({
					sent: 8,
					delivered: 8,
					failed: 0,
					pending: 0,
					unknown: 0,
					slow: 6,
					median_seconds: 1390,
				}),
			},
		],
	},
	play: async ({ canvasElement }) => {
		const row = within(canvasElement).getByRole("row", { name: /hidas/ });
		await expect(row).toHaveTextContent("23 min");
	},
};
