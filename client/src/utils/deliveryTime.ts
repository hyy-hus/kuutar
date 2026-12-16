/**
 * A delivery delay in seconds as a short duration: "8 s", "4 min", "2 h 15 min". Returns
 * null for a missing value.
 */
export function formatDeliveryTime(
	seconds: number | null | undefined,
	locale: string,
): string | null {
	if (seconds == null || !Number.isFinite(seconds)) return null;
	const unit = (value: number, unit: "second" | "minute" | "hour") =>
		new Intl.NumberFormat(locale, {
			style: "unit",
			unit,
			unitDisplay: "short",
			maximumFractionDigits: 0,
		}).format(value);
	const s = Math.max(0, Math.round(seconds));
	if (s < 60) return unit(s, "second");
	const minutes = Math.round(s / 60);
	if (minutes < 60) return unit(minutes, "minute");
	const hours = Math.floor(minutes / 60);
	const rest = minutes % 60;
	return rest
		? `${unit(hours, "hour")} ${unit(rest, "minute")}`
		: unit(hours, "hour");
}

/** The share of `part` in `whole` as a whole percentage, or null when there is nothing */
export function percentOf(part: number, whole: number): number | null {
	return whole > 0 ? Math.round((part / whole) * 100) : null;
}
