import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import en from "../../messages/en.json";
import fi from "../../messages/fi.json";
import sv from "../../messages/sv.json";
import { auditLabel, auditTargetLink } from "./auditAction";

/** Routine requests the server leaves out of the log (`audit::middleware::NOT_RECORDED`) */
const NOT_RECORDED = new Set([
	"POST /auth/refresh",
	"POST /email-templates/{key}/preview",
	"POST /news/read-all",
	"POST /news/{id}/read",
	"POST /reservations/check-conflicts",
]);

/** Every write route in the generated API types, as `METHOD /path` */
function writeRoutes(): string[] {
	const schema = readFileSync(
		new URL("../api/schema.d.ts", import.meta.url),
		"utf8",
	);
	const paths = schema.slice(
		schema.indexOf("export interface paths {"),
		schema.indexOf("export type webhooks"),
	);
	const routes: string[] = [];
	let current = "";
	for (const line of paths.split("\n")) {
		const path = line.match(/^ {4}"(\/[^"]*)": \{$/);
		if (path) current = path[1];
		const op = line.match(/^ {8}(post|put|patch|delete): operations/);
		if (op && current) routes.push(`${op[1].toUpperCase()} ${current}`);
	}
	return routes;
}

describe("auditLabel", () => {
	it("tells failed and successful sign-ins apart", () => {
		expect(auditLabel("POST", "/auth/login", 200)?.key).toBe("auditKirjautui");
		expect(auditLabel("POST", "/auth/login", 401)?.key).toBe(
			"auditKirjautuminenEpaonnistui",
		);
		expect(auditLabel("POST", "/auth/otp/verify", 429)?.key).toBe(
			"auditKoodikirjautuminenEpaonnistui",
		);
	});

	it("labels writes by their target type when the route has no label of its own", () => {
		expect(auditLabel("DELETE", "/groups/{id}", 204)?.key).toBe(
			"auditDeleteGroups",
		);
		expect(auditLabel("PUT", "/rounds/{id}/priorities", 200)?.key).toBe(
			"auditEditRounds",
		);
	});

	it("returns null for routes it cannot describe", () => {
		expect(auditLabel("POST", "/something/new", 200)).toBeNull();
		expect(auditLabel("GET", "/resources", 200)).toBeNull();
	});

	it("has a label for every recorded write route, in every language", () => {
		const routes = writeRoutes();
		expect(routes.length).toBeGreaterThan(50);
		const missing = routes
			.filter((route) => !NOT_RECORDED.has(route))
			.filter((route) => {
				const [method, path] = route.split(" ");
				return !auditLabel(method, path, 200);
			});
		expect(missing).toEqual([]);

		for (const route of routes) {
			const [method, path] = route.split(" ");
			for (const status of [200, 401]) {
				const label = auditLabel(method, path, status);
				if (!label) continue;
				for (const messages of [fi, sv, en] as Record<string, string>[]) {
					expect(messages[label.key], `${label.key} for ${route}`).toBeTruthy();
				}
			}
		}
	});
});

describe("auditTargetLink", () => {
	it("links targets that have a page", () => {
		expect(auditTargetLink("reservations", "r1")).toEqual({
			to: "/reservations/$id",
			params: { id: "r1" },
		});
		expect(auditTargetLink("users", "u1")?.to).toBe("/admin/users/$id");
	});

	it("does not link targets without a page or an id", () => {
		expect(auditTargetLink("email-templates", "booking_confirmed")).toBeNull();
		expect(auditTargetLink("users", null)).toBeNull();
		expect(auditTargetLink(null, "x")).toBeNull();
	});
});
