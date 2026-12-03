// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import {
	beginImpersonation,
	clearTokens,
	dropLegacyTokens,
	endImpersonation,
	getAccessToken,
	getAccessTokenExpiry,
	getRefreshToken,
	isImpersonating,
	storeTokens,
} from "./tokens";

const admin = { access_token: "admin-a", refresh_token: "admin-r" };
const user = { access_token: "user-a", refresh_token: "user-r" };

beforeEach(() => {
	clearTokens();
	localStorage.clear();
});

describe("token storage", () => {
	it("keeps the access token in memory and only the refresh token in storage", () => {
		storeTokens({ ...admin, expires_in: 900 }, 1_000);
		expect(getAccessToken()).toBe("admin-a");
		expect(getAccessTokenExpiry()).toBe(901_000);
		expect(getRefreshToken()).toBe("admin-r");
		expect(Object.keys(localStorage)).toEqual(["refresh_token"]);
		expect(JSON.stringify(localStorage)).not.toContain("admin-a");
	});

	it("clears both tokens", () => {
		storeTokens(admin);
		clearTokens();
		expect(getAccessToken()).toBeNull();
		expect(getAccessTokenExpiry()).toBeNull();
		expect(getRefreshToken()).toBeNull();
	});

	it("drops what earlier versions stored but keeps the session", () => {
		localStorage.setItem("access_token", "old-a");
		localStorage.setItem("token_expires_at", "123");
		localStorage.setItem("refresh_token", "old-r");
		localStorage.setItem(
			"impersonator_tokens",
			JSON.stringify({
				access_token: "admin-old-a",
				refresh_token: "admin-old-r",
				token_expires_at: "123",
				user_id: "user-1",
			}),
		);
		dropLegacyTokens();
		expect(localStorage.getItem("access_token")).toBeNull();
		expect(localStorage.getItem("token_expires_at")).toBeNull();
		expect(getRefreshToken()).toBe("old-r");
		expect(localStorage.getItem("impersonator_tokens")).not.toContain(
			"admin-old-a",
		);
		expect(endImpersonation()).toBe("user-1");
		expect(getRefreshToken()).toBe("admin-old-r");
	});
});

describe("impersonation", () => {
	beforeEach(() => storeTokens(admin));

	it("sets only the admin's refresh token aside and puts it back", () => {
		beginImpersonation("user-1", user);
		expect(isImpersonating()).toBe(true);
		expect(getAccessToken()).toBe("user-a");
		expect(getRefreshToken()).toBe("user-r");
		expect(localStorage.getItem("impersonator_tokens")).not.toContain(
			"admin-a",
		);

		expect(endImpersonation()).toBe("user-1");
		expect(isImpersonating()).toBe(false);
		// The admin's access token is fetched again with the refresh token
		expect(getAccessToken()).toBeNull();
		expect(getRefreshToken()).toBe("admin-r");
	});

	it("keeps the admin's token when impersonation starts again", () => {
		beginImpersonation("user-1", user);
		beginImpersonation("user-2", { access_token: "b", refresh_token: "c" });
		expect(endImpersonation()).toBe("user-1");
		expect(getRefreshToken()).toBe("admin-r");
	});

	it("leaves the tokens alone when not impersonating", () => {
		expect(endImpersonation()).toBeNull();
		expect(getAccessToken()).toBe("admin-a");
		expect(getRefreshToken()).toBe("admin-r");
	});

	it("ignores a corrupt stash", () => {
		localStorage.setItem("impersonator_tokens", "{not json");
		expect(isImpersonating()).toBe(false);
		expect(endImpersonation()).toBeNull();
	});
});
