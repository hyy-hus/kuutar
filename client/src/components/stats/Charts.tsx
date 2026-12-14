import { useState } from "react";
import { useTranslation } from "react-i18next";
import {
	Bar,
	BarChart,
	CartesianGrid,
	Legend,
	Line,
	LineChart,
	ResponsiveContainer,
	Tooltip,
	XAxis,
	YAxis,
} from "recharts";
import { Button } from "#/components/Button";
import { SegmentedControl } from "#/components/SegmentedControl";
import type { HeatCell, ResourceUsage, TrendPoint } from "#/hooks/useStats";
import { cn } from "#/utils/cn";
import {
	formatBucket,
	formatHours,
	formatPercent,
	formatRating,
	formatWait,
	heatLevel,
	type StatsBucket,
	visibleHours,
} from "#/utils/statsUtils";

// Text and grid use currentColor so they follow the light/dark text color
const TICK = { fill: "currentColor", fontSize: 12 };
// Single accent for bars (purple); dark mode uses a lighter step
const BAR_COLOR_CLASS =
	"[--bar:var(--color-purple-600)] dark:[--bar:var(--color-purple-400)]";
const TOOLTIP_STYLE = {
	background: "var(--color-stone-900, #1c1917)",
	border: "1px solid var(--color-stone-700, #44403c)",
	borderRadius: 6,
	color: "#fafaf9",
	fontSize: 12,
};

/** Bookings per day, week or month */
export function TrendChart({
	data,
	bucket,
	label,
}: {
	data: TrendPoint[];
	bucket: StatsBucket;
	label: string;
}) {
	const { t, i18n } = useTranslation();
	const rows = data.map((d) => ({
		...d,
		label: formatBucket(d.start, bucket, i18n.language),
	}));

	return (
		<div
			className={`h-56 text-stone-600 dark:text-stone-400 ${BAR_COLOR_CLASS}`}
			role="img"
			aria-label={label}
		>
			<ResponsiveContainer width="100%" height="100%">
				<BarChart
					data={rows}
					margin={{ top: 4, right: 4, bottom: 0, left: -20 }}
				>
					<CartesianGrid
						stroke="currentColor"
						strokeOpacity={0.2}
						vertical={false}
					/>
					<XAxis dataKey="label" tick={TICK} tickLine={false} minTickGap={8} />
					<YAxis tick={TICK} tickLine={false} allowDecimals={false} />
					<Tooltip
						contentStyle={TOOLTIP_STYLE}
						cursor={{ fill: "currentColor", fillOpacity: 0.1 }}
						formatter={(value, _name, item) => [
							`${value} · ${formatHours(Number(item.payload.hours), i18n.language)} h`,
							t("varaukset", "Varaukset"),
						]}
					/>
					<Bar dataKey="count" fill="var(--bar)" radius={[3, 3, 0, 0]} />
				</BarChart>
			</ResponsiveContainer>
		</div>
	);
}

/** Median approval time per day, week or month */
export function ApprovalTrendChart({
	data,
	bucket,
}: {
	data: { start: string; approved: number; median_hours?: number | null }[];
	bucket: StatsBucket;
}) {
	const { t, i18n } = useTranslation();
	const rows = data.map((d) => ({
		label: formatBucket(d.start, bucket, i18n.language),
		median: d.median_hours ?? 0,
		approved: d.approved,
	}));

	return (
		<div
			className={`h-48 text-stone-600 dark:text-stone-400 ${BAR_COLOR_CLASS}`}
			role="img"
			aria-label={t("hyvaksymisenMediaaniaika", "Hyväksymisen mediaaniaika")}
		>
			<ResponsiveContainer width="100%" height="100%">
				<BarChart
					data={rows}
					margin={{ top: 4, right: 4, bottom: 0, left: -20 }}
				>
					<CartesianGrid
						stroke="currentColor"
						strokeOpacity={0.2}
						vertical={false}
					/>
					<XAxis dataKey="label" tick={TICK} tickLine={false} minTickGap={8} />
					<YAxis tick={TICK} tickLine={false} unit=" h" />
					<Tooltip
						contentStyle={TOOLTIP_STYLE}
						cursor={{ fill: "currentColor", fillOpacity: 0.1 }}
						formatter={(value, _name, item) => [
							item.payload.approved
								? `${formatWait(Number(value), i18n.language)} (${item.payload.approved})`
								: "–",
							t("mediaani", "Mediaani"),
						]}
					/>
					<Bar dataKey="median" fill="var(--bar)" radius={[3, 3, 0, 0]} />
				</BarChart>
			</ResponsiveContainer>
		</div>
	);
}

/** A plain count per day, week or month, e.g. bug reports */
export function CountTrendChart({
	data,
	bucket,
	label,
	seriesName,
}: {
	data: { start: string; count: number }[];
	bucket: StatsBucket;
	label: string;
	/** Name of the count in the tooltip */
	seriesName: string;
}) {
	const { i18n } = useTranslation();
	const rows = data.map((d) => ({
		label: formatBucket(d.start, bucket, i18n.language),
		count: d.count,
	}));

	return (
		<div
			className={`h-48 text-stone-600 dark:text-stone-400 ${BAR_COLOR_CLASS}`}
			role="img"
			aria-label={label}
		>
			<ResponsiveContainer width="100%" height="100%">
				<BarChart
					data={rows}
					margin={{ top: 4, right: 4, bottom: 0, left: -20 }}
				>
					<CartesianGrid
						stroke="currentColor"
						strokeOpacity={0.2}
						vertical={false}
					/>
					<XAxis dataKey="label" tick={TICK} tickLine={false} minTickGap={8} />
					<YAxis tick={TICK} tickLine={false} allowDecimals={false} />
					<Tooltip
						contentStyle={TOOLTIP_STYLE}
						cursor={{ fill: "currentColor", fillOpacity: 0.1 }}
						formatter={(value) => [String(value), seriesName]}
					/>
					<Bar dataKey="count" fill="var(--bar)" radius={[3, 3, 0, 0]} />
				</BarChart>
			</ResponsiveContainer>
		</div>
	);
}

export interface RatingTrendPoint {
	start: string;
	booking_average?: number | null;
	booking_answers: number;
	survey_average?: number | null;
	survey_answers: number;
}

/**
 * Average booking and survey ratings per day, week or month on a 1–5 scale. The survey line is
 * dashed so the two can be told apart without colour; the lines skip buckets without answers.
 */
export function RatingTrendChart({
	data,
	bucket,
}: {
	data: RatingTrendPoint[];
	bucket: StatsBucket;
}) {
	const { t, i18n } = useTranslation();
	const bookingName = t("varaustenPalaute", "Varausten palaute");
	const surveyName = t("tyytyvaisyyskysely", "Tyytyväisyyskysely");
	const rows = data.map((d) => ({
		label: formatBucket(d.start, bucket, i18n.language),
		booking: d.booking_average ?? null,
		bookingAnswers: d.booking_answers,
		survey: d.survey_average ?? null,
		surveyAnswers: d.survey_answers,
	}));

	return (
		<div
			className={`h-56 text-stone-600 dark:text-stone-400 ${BAR_COLOR_CLASS} [--line2:var(--color-stone-500)] dark:[--line2:var(--color-stone-400)]`}
			role="img"
			aria-label={t("arviotAjanMittaan", "Arvosanat ajan mittaan")}
		>
			<ResponsiveContainer width="100%" height="100%">
				<LineChart
					data={rows}
					margin={{ top: 4, right: 8, bottom: 0, left: -20 }}
				>
					<CartesianGrid
						stroke="currentColor"
						strokeOpacity={0.2}
						vertical={false}
					/>
					<XAxis dataKey="label" tick={TICK} tickLine={false} minTickGap={8} />
					<YAxis
						tick={TICK}
						tickLine={false}
						domain={[1, 5]}
						ticks={[1, 2, 3, 4, 5]}
					/>
					<Tooltip
						contentStyle={TOOLTIP_STYLE}
						formatter={(value, name, item) => {
							const answers =
								name === bookingName
									? item.payload.bookingAnswers
									: item.payload.surveyAnswers;
							return [
								`${formatRating(Number(value), i18n.language)} (${answers})`,
								name,
							];
						}}
					/>
					<Legend wrapperStyle={{ fontSize: 12 }} />
					<Line
						type="monotone"
						dataKey="booking"
						name={bookingName}
						stroke="var(--bar)"
						strokeWidth={2}
						dot={{ r: 3, fill: "var(--bar)" }}
						connectNulls
						isAnimationActive={false}
					/>
					<Line
						type="monotone"
						dataKey="survey"
						name={surveyName}
						stroke="var(--line2)"
						strokeWidth={2}
						strokeDasharray="5 4"
						dot={{ r: 3, fill: "var(--line2)" }}
						connectNulls
						isAnimationActive={false}
					/>
				</LineChart>
			</ResponsiveContainer>
		</div>
	);
}

const HEAT_CLASSES = [
	"bg-stone-200 dark:bg-stone-800",
	"bg-purple-200 dark:bg-purple-950",
	"bg-purple-300 dark:bg-purple-900",
	"bg-purple-500 dark:bg-purple-700",
	"bg-purple-700 dark:bg-purple-400",
] as const;

type HourMode = "all" | "active";

/**
 * Weekday × hour grid coloured by how much of the time the resources were booked. Shows the
 * whole day by default; the toggle trims it to the hours that have any bookings.
 */
export function BusyHoursHeatmap({ cells }: { cells: HeatCell[] }) {
	const { t, i18n } = useTranslation();
	const [mode, setMode] = useState<HourMode>("all");
	const byKey = new Map(cells.map((c) => [`${c.weekday}-${c.hour}`, c]));
	const max = Math.max(0, ...cells.map((c) => c.occupancy));
	const hours = visibleHours(cells, mode === "active");
	// 2024-01-01 was a Monday
	const weekdayName = (d: number) =>
		new Date(Date.UTC(2024, 0, 1 + d)).toLocaleDateString(i18n.language, {
			weekday: "short",
			timeZone: "UTC",
		});
	const pad = (h: number) => String(h).padStart(2, "0");

	return (
		<div className="space-y-3">
			<SegmentedControl
				aria-label={t("naytettavatTunnit", "Näytettävät tunnit")}
				value={mode}
				onChange={setMode}
				options={[
					{ value: "all", label: t("koko24h", "24 h") },
					{ value: "active", label: t("vainVaratutTunnit", "Varatut tunnit") },
				]}
			/>
			<div className="overflow-x-auto">
				<table
					className="w-full border-separate border-spacing-0.5 text-xs tabular-nums text-stone-600 dark:text-stone-400"
					aria-label={t(
						"kayttoasteViikonpaivittainJaTunneittain",
						"Käyttöaste viikonpäivittäin ja tunneittain",
					)}
				>
					<thead>
						<tr>
							<th />
							{hours.map((h) => (
								<th
									key={h}
									scope="col"
									className="font-normal min-w-5 text-center"
								>
									{h % 2 === 0 || mode === "active" ? h : ""}
								</th>
							))}
						</tr>
					</thead>
					<tbody>
						{Array.from({ length: 7 }, (_, d) => d).map((d) => (
							<tr key={d}>
								<th scope="row" className="font-normal pr-2 text-right">
									{weekdayName(d)}
								</th>
								{hours.map((h) => {
									const cell = byKey.get(`${d}-${h}`);
									const occupancy = cell?.occupancy ?? 0;
									return (
										<td
											key={h}
											title={`${weekdayName(d)} ${pad(h)}–${pad((h + 1) % 24)} · ${formatPercent(occupancy, i18n.language)} · ${formatHours(cell?.hours ?? 0, i18n.language)} h`}
											className={`h-6 min-w-5 rounded-sm ${HEAT_CLASSES[heatLevel(occupancy, max)]}`}
										/>
									);
								})}
							</tr>
						))}
					</tbody>
				</table>
			</div>
			<div
				className="flex items-center gap-2 text-xs text-stone-600 dark:text-stone-400"
				aria-hidden="true"
			>
				<span>{t("tilastotVahemman", "Vähemmän")}</span>
				{HEAT_CLASSES.map((cls) => (
					<span key={cls} className={`size-4 rounded-sm ${cls}`} />
				))}
				<span>{t("tilastotEnemman", "Enemmän")}</span>
				{max > 0 && (
					<span className="ml-2">
						{t("ruuhkaisinTuntiKayttoaste", "ruuhkaisin tunti {{percent}}", {
							percent: formatPercent(max, i18n.language),
						})}
					</span>
				)}
			</div>
		</div>
	);
}

export interface BarListRow {
	key: string;
	label: string;
	/** Bar length relative to the largest value */
	value: number;
	/** Right-aligned figures */
	detail: string;
	muted?: boolean;
}

/** Rows shown before "show all" in a long list */
const BAR_LIST_LIMIT = 8;

/** Labelled horizontal bars, for rankings and distributions. Long lists start collapsed. */
export function BarList({
	rows,
	limit = BAR_LIST_LIMIT,
}: {
	rows: BarListRow[];
	limit?: number;
}) {
	const { t } = useTranslation();
	const [expanded, setExpanded] = useState(false);
	const max = Math.max(0, ...rows.map((r) => r.value)) || 1;
	// Collapsing a single row would save nothing
	const collapsible = rows.length > limit + 1;
	const shown = collapsible && !expanded ? rows.slice(0, limit) : rows;

	return (
		<div className="space-y-3">
			<ul className="space-y-3">
				{shown.map((r) => (
					<li key={r.key} className="space-y-1">
						<div className="flex items-center justify-between gap-2 text-sm">
							<span
								className={cn(
									"font-medium truncate",
									r.muted
										? "text-stone-600 dark:text-stone-400"
										: "text-stone-900 dark:text-stone-100",
								)}
							>
								{r.label}
							</span>
							<span className="text-xs tabular-nums text-stone-600 dark:text-stone-400 shrink-0">
								{r.detail}
							</span>
						</div>
						<div className="h-2 w-full bg-stone-200 dark:bg-stone-800 rounded-full overflow-hidden">
							<div
								className="h-full bg-purple-600 dark:bg-purple-500 rounded-full"
								style={{ width: `${Math.round((r.value / max) * 100)}%` }}
							/>
						</div>
					</li>
				))}
			</ul>
			{collapsible && (
				<Button
					variant="ghost"
					size="sm"
					aria-expanded={expanded}
					onClick={() => setExpanded((e) => !e)}
				>
					{expanded
						? t("naytaVahemman", "Näytä vähemmän")
						: t("naytaKaikkiN", "Näytä kaikki {{count}}", {
								count: rows.length,
							})}
				</Button>
			)}
		</div>
	);
}

/** Resources by booked hours, with how full each was; unused ones last and muted */
export function ResourceUsageList({
	data,
	showOccupancy = true,
}: {
	data: ResourceUsage[];
	showOccupancy?: boolean;
}) {
	const { t, i18n } = useTranslation();

	return (
		<BarList
			rows={data.map((r) => ({
				key: r.resource_id,
				label: r.resource_name,
				value: r.hours,
				muted: r.count === 0,
				detail: [
					`${r.count} ${t("kpl", "kpl")}`,
					`${formatHours(r.hours, i18n.language)} h`,
					showOccupancy ? formatPercent(r.occupancy, i18n.language) : null,
				]
					.filter(Boolean)
					.join(" · "),
			}))}
		/>
	);
}
