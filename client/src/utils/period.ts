import { formatYYYYMMDD, parseLocalDate } from "#/utils/date";

/** Selectable reservation list periods, in months */
export const PERIOD_MONTHS = [1, 3, 6, 12] as const;

export type PeriodMonths = (typeof PERIOD_MONTHS)[number];

/** A period length for `PeriodNavigator`: a number of months, or a Monday-to-Sunday week */
export type PeriodLength = PeriodMonths | "week";

/** Reads a `months` search param, ignoring anything that is not a supported period */
export const parsePeriodMonths = (value: unknown): PeriodMonths | undefined =>
	PERIOD_MONTHS.find((months) => months === value);

/** Snaps a date to the start of its month, or to the start of its year for 12-month periods */
export const startOfPeriod = (d: Date, months: PeriodMonths): Date =>
	new Date(d.getFullYear(), months === 12 ? 0 : d.getMonth(), 1);

/** Resolves the calendar-aligned period containing `startDate` (default: today) */
export function getPeriodRange(
	startDate: string | undefined,
	months: PeriodMonths,
) {
	const start = startOfPeriod(
		startDate ? parseLocalDate(startDate) : new Date(),
		months,
	);
	// End is the last millisecond before the next period starts
	const end = new Date(start);
	end.setMonth(end.getMonth() + months);
	end.setMilliseconds(-1);

	return {
		start,
		startDateISO: start.toISOString(),
		endDateISO: end.toISOString(),
	};
}

/** Start date (YYYY-MM-DD) of the period `direction` steps away from `start` */
export function shiftPeriod(
	start: Date,
	months: PeriodMonths,
	direction: 1 | -1,
): string {
	const next = new Date(start);
	next.setMonth(next.getMonth() + months * direction);
	return formatYYYYMMDD(next);
}

/**
 * Splits `start`..`end` into consecutive parts of at most `maxDays` days, for APIs that cap
 * the length of one listing. Returns nothing when `end` is not after `start`.
 */
export function splitRange(
	start: Date,
	end: Date,
	maxDays: number,
): { startISO: string; endISO: string }[] {
	const step = maxDays * 24 * 60 * 60 * 1000;
	const parts: { startISO: string; endISO: string }[] = [];
	for (let from = start.getTime(); from < end.getTime(); from += step) {
		const to = Math.min(from + step, end.getTime());
		parts.push({
			startISO: new Date(from).toISOString(),
			endISO: new Date(to).toISOString(),
		});
	}
	return parts;
}

/** Monday 00:00 (local time) of the week containing `d` */
export function startOfWeek(d: Date): Date {
	const start = new Date(d.getFullYear(), d.getMonth(), d.getDate());
	// getDay(): Sunday = 0, so Monday-based weeks shift Sunday back six days
	start.setDate(start.getDate() - ((start.getDay() + 6) % 7));
	return start;
}

/** The Monday-to-Sunday week containing `startDate` (default: today), in local time */
export function getWeekRange(startDate: string | undefined) {
	const start = startOfWeek(startDate ? parseLocalDate(startDate) : new Date());
	// Calendar arithmetic, not 7 × 24 h, so weeks with a clock change stay whole
	const end = new Date(start);
	end.setDate(end.getDate() + 7);
	end.setMilliseconds(-1);
	return {
		start,
		startDateISO: start.toISOString(),
		endDateISO: end.toISOString(),
	};
}

/** Start date (YYYY-MM-DD) of the week `direction` steps away from `start` */
export function shiftWeek(start: Date, direction: 1 | -1): string {
	const next = new Date(start);
	next.setDate(next.getDate() + 7 * direction);
	return formatYYYYMMDD(next);
}
