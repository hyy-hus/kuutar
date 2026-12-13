import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { useState } from "react";
import { expect, fn, userEvent, within } from "storybook/test";
import { RatingInput } from "./RatingInput";

const meta = {
	title: "Components/RatingInput",
	component: RatingInput,
	args: { label: "Miten meni?", value: null, onChange: fn() },
	render: function Render(args) {
		const [value, setValue] = useState<number | null>(args.value);
		return (
			<RatingInput
				{...args}
				value={value}
				onChange={(n) => {
					setValue(n);
					args.onChange(n);
				}}
			/>
		);
	},
} satisfies Meta<typeof RatingInput>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Nothing picked yet */
export const Empty: Story = {
	play: async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole("radio", { name: "4" }));
		await expect(args.onChange).toHaveBeenCalledWith(4);
		await expect(canvas.getByRole("radio", { name: "4" })).toBeChecked();
	},
};

/** A rating picked */
export const Picked: Story = { args: { value: 5 } };

/** While the answer is being sent */
export const Disabled: Story = { args: { value: 3, disabled: true } };
