import { useId } from "react";
import { useTranslation } from "react-i18next";
import { DateInput } from "#/components/DateInput";
import { Input } from "#/components/Input";
import { SegmentedControl } from "#/components/SegmentedControl";
import {
	lastReservableDay,
	nextOpeningMonth,
	ruleOfType,
	type WindowRule,
	type WindowState,
	type WindowType,
} from "#/utils/bookingWindow";
import { parseLocalDate, useDateFormatter } from "#/utils/date";

interface BookingWindowFieldsProps {
	value: WindowRule;
	onChange: (rule: WindowRule) => void;
	/** Offers "Oletus" (follow the system-wide window); for resources */
	allowDefault?: boolean;
	/** What the default is, shown when "Oletus" is chosen */
	defaultSummary?: React.ReactNode;
}

const labelClass = "text-sm font-medium text-stone-800 dark:text-stone-200";

/** Whole numbers only; empty or junk input falls back to the field's minimum */
const toInt = (raw: string, min: number) => {
	const n = Number.parseInt(raw, 10);
	return Number.isNaN(n) ? min : n;
};

/**
 * Picks how far ahead non-admins can reserve: no limit, a rolling number of days, or whole
 * months that open in steps. Admins and reservation round applications are never limited.
 */
export function BookingWindowFields({
	value,
	onChange,
	allowDefault = false,
	defaultSummary,
}: BookingWindowFieldsProps) {
	const { t } = useTranslation();
	const { formatDateOnly } = useDateFormatter();
	const id = useId();

	const options: { value: WindowType; label: string }[] = [
		...(allowDefault
			? [{ value: "default" as const, label: t("ikkunaOletus", "Oletus") }]
			: []),
		{ value: "none", label: t("ikkunaEiRajaa", "Ei rajaa") },
		{ value: "rolling", label: t("ikkunaLiukuva", "Liukuva") },
		{ value: "steps", label: t("ikkunaJaksoittain", "Jaksoittain") },
		{ value: "until", label: t("ikkunaPaivaan", "Päivämäärään asti") },
	];

	const description = () => {
		switch (value.type) {
			case "default":
				return defaultSummary;
			case "none":
				return t("ikkunaEiRajaaKuvaus", "Varata voi kuinka pitkälle tahansa.");
			case "rolling":
				return t(
					"ikkunaLiukuvaKuvaus",
					"Varata voi {{days}} päivää eteenpäin.",
					{
						days: value.days,
					},
				);
			case "steps":
				return t(
					"ikkunaJaksoittainKuvaus",
					"Auki on {{months}} kuukautta kuluva kuukausi mukaan lukien. Seuraava kuukausi avautuu kuun {{day}}. päivänä klo {{time}}.",
					{
						months: value.months,
						day: value.open_day,
						time: value.open_time.slice(0, 5).replace(":", "."),
					},
				);
			case "until":
				return t(
					"ikkunaPaivaanKuvaus",
					"Varata voi {{date}} asti, esimerkiksi ennen kuin resurssi poistuu käytöstä.",
					{ date: formatDateOnly(parseLocalDate(value.date)) },
				);
		}
	};

	return (
		<div className="space-y-3">
			<SegmentedControl
				aria-label={t("varausikkuna", "Varausikkuna")}
				options={options}
				value={value.type}
				onChange={(type) => onChange(ruleOfType(type, value))}
			/>

			{value.type === "rolling" && (
				<div className="space-y-1">
					<label htmlFor={`${id}-days`} className={labelClass}>
						{t("paiviaEteenpain", "Päiviä eteenpäin")}
					</label>
					<Input
						id={`${id}-days`}
						type="number"
						min={1}
						max={3650}
						value={value.days}
						onChange={(e) =>
							onChange({ ...value, days: toInt(e.target.value, 1) })
						}
						className="w-32"
					/>
				</div>
			)}

			{value.type === "steps" && (
				<div className="flex flex-wrap gap-4">
					<div className="space-y-1">
						<label htmlFor={`${id}-months`} className={labelClass}>
							{t("kuukausiaAuki", "Kuukausia auki")}
						</label>
						<Input
							id={`${id}-months`}
							type="number"
							min={1}
							max={60}
							value={value.months}
							onChange={(e) =>
								onChange({ ...value, months: toInt(e.target.value, 1) })
							}
							className="w-28"
						/>
					</div>
					<div className="space-y-1">
						<label htmlFor={`${id}-day`} className={labelClass}>
							{t("avautuuKuunPaivana", "Avautuu kuun päivänä")}
						</label>
						<Input
							id={`${id}-day`}
							type="number"
							min={1}
							max={28}
							value={value.open_day}
							onChange={(e) =>
								onChange({ ...value, open_day: toInt(e.target.value, 1) })
							}
							className="w-28"
						/>
					</div>
					<div className="space-y-1">
						<label htmlFor={`${id}-time`} className={labelClass}>
							{t("kello", "Kello")}
						</label>
						<Input
							id={`${id}-time`}
							type="time"
							value={value.open_time.slice(0, 5)}
							onChange={(e) =>
								e.target.value &&
								onChange({ ...value, open_time: `${e.target.value}:00` })
							}
							className="w-32"
						/>
					</div>
				</div>
			)}

			{value.type === "until" && (
				<div className="space-y-1">
					<label htmlFor={`${id}-until`} className={labelClass}>
						{t("viimeinenVarattavaPaiva", "Viimeinen varattava päivä")}
					</label>
					<DateInput
						id={`${id}-until`}
						value={value.date}
						onChange={(e) =>
							e.target.value && onChange({ ...value, date: e.target.value })
						}
						className="w-auto"
					/>
				</div>
			)}

			<p className="text-sm text-stone-600 dark:text-stone-400">
				{description()}{" "}
				{t(
					"ikkunaEiKoskeYllapitoa",
					"Rajoitus ei koske ylläpitäjiä eikä varauskierrosten hakemuksia.",
				)}
			</p>
		</div>
	);
}

/** Where a saved booking window stands now, as one sentence; nothing without a limit */
export function WindowSummary({
	state,
}: {
	state: WindowState | null | undefined;
}) {
	const { t } = useTranslation();
	const { formatDateOnly, formatDateTime, formatMonthYear } =
		useDateFormatter();
	const last = lastReservableDay(state);
	if (!last) return null;
	const month = nextOpeningMonth(state);
	const opensAt = state?.next_opens_at;
	const monthName = month ? formatMonthYear(month) : "";
	return (
		<span>
			{t("nytVoiVarataAsti", "Nyt voi varata {{date}} asti.", {
				date: formatDateOnly(last),
			})}
			{month &&
				opensAt &&
				` ${t("kuukausiAvautuu", "{{month}} avautuu {{date}}.", {
					month: monthName.charAt(0).toUpperCase() + monthName.slice(1),
					date: formatDateTime(opensAt),
				})}`}
		</span>
	);
}
