import type { Meta, StoryObj } from "@storybook/tanstack-react";
import { HttpResponse, http } from "msw";
import { useState } from "react";
import { ModeratorFields, type ModeratorValue } from "./ModeratorFields";

// Fictional people and groups only
const users = [
	{
		id: "u1",
		name: "Aino Esimerkki",
		email: "aino@example.test",
		role: "user",
	},
	{
		id: "u2",
		name: "Bertil Testare",
		email: "bertil@example.test",
		role: "user",
	},
	{ id: "u3", name: "Dev Admin", email: "admin@example.test", role: "admin" },
];
const groups = [
	{ id: "g1", name: "Juhlatoimikunta" },
	{ id: "g2", name: "Henkilökunta" },
];

const meta = {
	title: "Components/ModeratorFields",
	component: ModeratorFields,
	args: { value: { userIds: [], groupIds: [] }, onChange: () => {} },
	beforeEach({ msw }) {
		msw.use(
			http.get("*/users", () => HttpResponse.json(users)),
			http.get("*/groups", () => HttpResponse.json(groups)),
		);
	},
} satisfies Meta<typeof ModeratorFields>;
export default meta;
type Story = StoryObj<typeof meta>;

function Editable({ inherited }: { inherited?: ModeratorValue }) {
	const [value, setValue] = useState<ModeratorValue>({
		userIds: ["u1"],
		groupIds: [],
	});
	return (
		<ModeratorFields value={value} onChange={setValue} inherited={inherited} />
	);
}

/** In the collection form */
export const Collection: Story = { render: () => <Editable /> };

/** In a resource form, with the collection's moderators shown above */
export const ResourceWithInherited: Story = {
	render: () => <Editable inherited={{ userIds: ["u2"], groupIds: ["g1"] }} />,
};
