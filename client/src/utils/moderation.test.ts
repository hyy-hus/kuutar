import { describe, expect, it } from "vitest";
import { canDecide, isStaff } from "./moderation";

const on = (...ids: string[]) => ({
	occurrences: ids.map((resource_id) => ({ resource_id })),
});
const moderator = { isAdmin: false, moderatedIds: new Set(["hall", "sauna"]) };

describe("canDecide", () => {
	it("lets a moderator decide only when every resource is theirs", () => {
		expect(canDecide(on("hall"), moderator)).toBe(true);
		expect(canDecide(on("hall", "sauna"), moderator)).toBe(true);
		expect(canDecide(on("hall", "van"), moderator)).toBe(false);
		expect(canDecide(on(), moderator)).toBe(false);
	});

	it("lets admins decide everything", () => {
		const admin = { isAdmin: true, moderatedIds: new Set<string>() };
		expect(canDecide(on("van"), admin)).toBe(true);
		expect(canDecide({}, admin)).toBe(true);
	});
});

describe("isStaff", () => {
	it("covers admins and moderators", () => {
		expect(isStaff(moderator)).toBe(true);
		expect(isStaff({ isAdmin: true, moderatedIds: new Set() })).toBe(true);
		expect(isStaff({ isAdmin: false, moderatedIds: new Set() })).toBe(false);
	});
});
