import type { components } from "#/api/schema";
import { formatYYYYMMDD } from "#/utils/date";

export type WindowRule = components["schemas"]["WindowRule"];
export type WindowState = components["schemas"]["WindowState"];
export type WindowType = WindowRule["type"];

/*
 * The server works out where a booking window stands (`booking_window_state`); these helpers
 * only read that answer, so the step arithmetic lives in one place.
 */

/** Whether a time starting at `start` is past the window, so a non-admin cannot reserve it */
export function startsAfterWindow(
	start: Date | string,
	state: WindowState | null | undefined,
): boolean {
	if (!state?.reservable_before) return false;
	return (
		new Date(start).getTime() >= new Date(state.reservable_before).getTime()
	);
}

/** The last day that can be reserved now (any moment on it), or null without a limit */
export function lastReservableDay(
	state: WindowState | null | undefined,
): Date | null {
	return state?.reservable_before
		? new Date(new Date(state.reservable_before).getTime() - 1)
		: null;
}

/** A moment in the month that opens next (stepped windows), or null */
export function nextOpeningMonth(
	state: WindowState | null | undefined,
): Date | null {
	return state?.next_reservable_before
		? new Date(new Date(state.next_reservable_before).getTime() - 1)
		: null;
}

/** A complete rule of `type`, keeping the numbers of `previous` when it already had them */
export function ruleOfType(
	type: WindowType,
	previous?: WindowRule,
	today: Date = new Date(),
): WindowRule {
	switch (type) {
		case "until": {
			if (previous?.type === "until") return previous;
			// Three months ahead until the admin picks the day
			const date = new Date(today);
			date.setMonth(date.getMonth() + 3);
			return { type, date: formatYYYYMMDD(date) };
		}
		case "rolling":
			return {
				type,
				days: previous?.type === "rolling" ? previous.days : 14,
			};
		case "steps":
			return previous?.type === "steps"
				? previous
				: { type, months: 2, open_day: 1, open_time: "09:00:00" };
		case "default":
		case "none":
			return { type };
	}
}
