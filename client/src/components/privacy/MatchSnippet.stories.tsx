import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { expect, within } from "storybook/test";
import { MatchSnippet } from "./MatchSnippet";

const meta = {
	title: "Components/MatchSnippet",
	component: MatchSnippet,
	args: {
		text: "Yhteyshenkilö Aino Esimerkki vastaa avaimista.",
		query: "aino",
	},
} satisfies Meta<typeof MatchSnippet>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Short: Story = {
	play: async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByText("Aino").tagName).toBe("MARK");
	},
};

export const LongText: Story = {
	args: {
		text: `${"Hallituksen kokous pidetään kerhohuoneessa, ja paikalle tulee noin kaksikymmentä jäsentä. ".repeat(3)}Avaimet noutaa Aino Esimerkki (aino@example.test) toimistolta. ${"Tila siivotaan kokouksen jälkeen ja roskat viedään pihalle. ".repeat(3)}`,
		query: "aino@example",
	},
	play: async ({ canvasElement }) => {
		await expect(canvasElement.textContent).toMatch(/^… .* …$/);
		await expect(within(canvasElement).getByText("aino@example").tagName).toBe(
			"MARK",
		);
	},
};

export const NotFoundInText: Story = {
	args: { text: '{"url":"/calendar","note":"A\\u00efno"}', query: "aïno" },
	play: async ({ canvasElement }) => {
		await expect(canvasElement.querySelector("mark")).toBeNull();
	},
};
