import {
	getPeriodRange,
	getWeekRange,
	type PeriodLength,
	parsePeriodMonths,
} from "#/utils/period";

/** Period lengths the stats page offers */
export const STATS_LENGTHS = [
	"week",
	1,
	3,
	6,
	12,
] as const satisfies readonly PeriodLength[];
export type StatsLength = (typeof STATS_LENGTHS)[number];
export const DEFAULT_STATS_LENGTH: StatsLength = 3;

/** Step of a trend series, as the API reports it */
export type StatsBucket = "day" | "week" | "month";

/** Reads the `months` search param: a month count or "week", else the default */
export function parseStatsLength(value: unknown): StatsLength {
	if (value === "week") return "week";
	return parsePeriodMonths(value) ?? DEFAULT_STATS_LENGTH;
}

/**
 * The calendar-aligned period containing `startDate` (default: today): its first day for the
 * navigator, and `from`/`to` for the API (`to` exclusive)
 */
export function getStatsPeriod(
	startDate: string | undefined,
	length: StatsLength,
) {
	const range =
		length === "week"
			? getWeekRange(startDate)
			: getPeriodRange(startDate, length);
	// The ranges end on the last millisecond; the API wants the exclusive end
	const to = new Date(new Date(range.endDateISO).getTime() + 1);
	return { start: range.start, from: range.startDateISO, to: to.toISOString() };
}

/** Reads a `resources` search param: a list or a comma-separated string */
export function parseResourceIds(value: unknown): string[] | undefined {
	if (Array.isArray(value))
		return value.filter((v): v is string => typeof v === "string");
	if (typeof value === "string") return value.split(",").filter(Boolean);
	return undefined;
}

/** Heatmap intensity from 0 (empty) to 4 (busiest) */
export function heatLevel(value: number, max: number): 0 | 1 | 2 | 3 | 4 {
	if (value <= 0 || max <= 0) return 0;
	return Math.min(4, Math.max(1, Math.ceil((value / max) * 4))) as
		| 1
		| 2
		| 3
		| 4;
}

/** Hours of the day to show: all 24, or only from the first to the last hour with any booking */
export function visibleHours(
	cells: { hour: number; hours: number }[],
	onlyActive: boolean,
): number[] {
	const all = Array.from({ length: 24 }, (_, h) => h);
	if (!onlyActive) return all;
	const active = cells.filter((c) => c.hours > 0).map((c) => c.hour);
	if (active.length === 0) return all;
	const first = Math.min(...active);
	const last = Math.max(...active);
	return all.slice(first, last + 1);
}

/** Short label for a trend point starting on `start` (YYYY-MM-DD) */
export function formatBucket(
	start: string,
	bucket: StatsBucket,
	locale: string,
): string {
	const [year, month, day] = start.split("-").map(Number);
	if (!year || !month || !day) return start;
	const date = new Date(Date.UTC(year, month - 1, day));
	if (bucket === "month") {
		return date.toLocaleDateString(locale, {
			month: "short",
			year: "2-digit",
			timeZone: "UTC",
		});
	}
	return date.toLocaleDateString(locale, {
		day: "numeric",
		month: "numeric",
		timeZone: "UTC",
	});
}

/** Hours with at most one decimal, dropping a trailing ".0" */
export function formatHours(hours: number, locale: string): string {
	return hours.toLocaleString(locale, { maximumFractionDigits: 1 });
}

/** A 0..1 ratio as a percentage; one decimal below 10 % so small values don't read as 0 */
export function formatPercent(ratio: number, locale: string): string {
	return ratio.toLocaleString(locale, {
		style: "percent",
		maximumFractionDigits: ratio > 0 && ratio < 0.1 ? 1 : 0,
	});
}

/** A waiting time in hours as minutes, hours or days, whichever reads best */
export function formatWait(hours: number, locale: string): string {
	const unit = (value: number, unit: "minute" | "hour" | "day") =>
		new Intl.NumberFormat(locale, {
			style: "unit",
			unit,
			unitDisplay: "short",
			maximumFractionDigits: unit === "minute" ? 0 : 1,
		}).format(value);
	if (hours < 1) return unit(Math.max(1, Math.round(hours * 60)), "minute");
	if (hours < 48) return unit(hours, "hour");
	return unit(hours / 24, "day");
}

/** A 1–5 average with one decimal, or a dash without answers */
export function formatRating(
	average: number | null | undefined,
	locale: string,
): string {
	if (average == null) return "–";
	return average.toLocaleString(locale, {
		minimumFractionDigits: 1,
		maximumFractionDigits: 1,
	});
}

/** Answers per rating (index 0 = rating 1) as rows from 5 down to 1 */
export function ratingRows(
	distribution: number[],
): { rating: number; count: number }[] {
	return [5, 4, 3, 2, 1].map((rating) => ({
		rating,
		count: distribution[rating - 1] ?? 0,
	}));
}
