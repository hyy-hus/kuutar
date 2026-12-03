import type { components } from "#/api/schema";

type ReservationWithOccurrences =
	components["schemas"]["ReservationWithOccurrences"];

/** Joins lists of the same reservations fetched for different ranges */
export function mergeReservations(
	lists: ReservationWithOccurrences[],
): ReservationWithOccurrences[] {
	const byId = new Map<string, ReservationWithOccurrences>();
	for (const r of lists) {
		const seen = byId.get(r.id);
		if (!seen) {
			byId.set(r.id, { ...r, occurrences: [...(r.occurrences ?? [])] });
			continue;
		}
		const ids = new Set(seen.occurrences?.map((o) => o.id));
		for (const o of r.occurrences ?? []) {
			if (!ids.has(o.id)) seen.occurrences?.push(o);
		}
	}
	return [...byId.values()];
}
