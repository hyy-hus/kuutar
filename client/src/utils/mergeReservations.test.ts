import { describe, expect, it } from "vitest";
import { mergeReservations } from "./mergeReservations";

const occ = (id: string) => ({
	id,
	reservation_id: "r",
	resource_id: "res",
	start_time: "2027-01-01T10:00:00Z",
	end_time: "2027-01-01T11:00:00Z",
	created_at: "2026-12-01T00:00:00Z",
});

const reservation = (id: string, occurrenceIds: string[]) =>
	({
		id,
		title: id,
		occurrences: occurrenceIds.map(occ),
	}) as unknown as Parameters<typeof mergeReservations>[0][number];

describe("mergeReservations", () => {
	it("joins the occurrences of a reservation listed in several ranges", () => {
		const merged = mergeReservations([
			reservation("a", ["1", "2"]),
			reservation("b", ["3"]),
			reservation("a", ["2", "4"]),
		]);
		expect(merged.map((r) => r.id)).toEqual(["a", "b"]);
		expect(merged[0].occurrences?.map((o) => o.id)).toEqual(["1", "2", "4"]);
	});

	it("does not change the lists it was given", () => {
		const first = reservation("a", ["1"]);
		mergeReservations([first, reservation("a", ["2"])]);
		expect(first.occurrences?.map((o) => o.id)).toEqual(["1"]);
	});
});
