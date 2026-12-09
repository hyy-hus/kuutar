// src/components/calendar/Calendar.tsx

import { Link, useNavigate } from "@tanstack/react-router";
import {
	AlertOctagon,
	CalendarCheck,
	ChevronLeft,
	ChevronRight,
	Clock,
	Loader2,
	Plus,
	Rows2,
	Rows3,
	Rows4,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { useIsAdmin } from "#/hooks/useAuth";
import { useCollections } from "#/hooks/useCollections";
import { useReservableBlocks } from "#/hooks/useReservableBlocks";
import { useReservations } from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { useRestrictions } from "#/hooks/useRestrictions";
import type { CalendarSearch, CalendarViewMode } from "#/routes/_app/calendar";
import {
	buildCalendarEvents,
	type CalendarGroupBy,
	eventGrouping,
	todayColumnIndex,
} from "#/utils/calendarUtils";
import { cn } from "#/utils/cn";
import {
	addDays,
	formatYYYYMMDD,
	localDayRangeISO,
	monthGridRange,
	parseLocalDate,
	startOfMonth,
	startOfWeek,
	useDateFormatter,
} from "#/utils/date";
import { addMinutes, resolveDefaultDuration } from "#/utils/duration";
import { DateInput } from "../DateInput";
import { FilterBar } from "../FilterBar";
import { PageHeader } from "../PageHeader";
import { SegmentedControl } from "../SegmentedControl";
import { Select } from "../Select";
import { AgendaView } from "./AgendaView";
import { MonthView } from "./MonthView";
import { ResourceDayView } from "./ResourceDayView";
import { groupResources, ResourceFilter } from "./ResourceFilter";
import { useIsMobile } from "./useIsMobile";
import { WeekView } from "./WeekView";

interface CalendarProps {
	startStr: string;
	view: CalendarViewMode;
	/** Number of day columns in the days view */
	days: number;
	selectedResourceIds?: string[];
	onSearchChange: (nextSearch: CalendarSearch) => void;
}

/** Height of one hour row in rem, from most compact to roomiest */
const HOUR_HEIGHTS = [3, 5, 7] as const;
type HourHeight = (typeof HOUR_HEIGHTS)[number];
const DEFAULT_HOUR_HEIGHT: HourHeight = 5;
/** Icon for each row height: more rows for more compact */
const HOUR_HEIGHT_ICONS = { 3: Rows4, 5: Rows3, 7: Rows2 } as const;
const HOUR_HEIGHT_STORAGE_KEY = "kuutar.calendar.hourHeight";

const GROUP_BY_OPTIONS: readonly CalendarGroupBy[] = [
	"resource",
	"booker",
	"time",
];
const DEFAULT_GROUP_BY: CalendarGroupBy = "resource";
const GROUP_BY_STORAGE_KEY = "kuutar.calendar.groupBy";

/** Reads the remembered grouping; storage can be unavailable (e.g. private mode) */
function readStoredGroupBy(): CalendarGroupBy {
	try {
		const stored = localStorage.getItem(GROUP_BY_STORAGE_KEY);
		return GROUP_BY_OPTIONS.find((g) => g === stored) ?? DEFAULT_GROUP_BY;
	} catch {
		return DEFAULT_GROUP_BY;
	}
}

/** Reads the remembered row height; storage can be unavailable (e.g. private mode) */
function readStoredHourHeight(): HourHeight {
	try {
		const stored = Number(localStorage.getItem(HOUR_HEIGHT_STORAGE_KEY));
		return HOUR_HEIGHTS.find((h) => h === stored) ?? DEFAULT_HOUR_HEIGHT;
	} catch {
		return DEFAULT_HOUR_HEIGHT;
	}
}

export function Calendar({
	startStr,
	view,
	days,
	selectedResourceIds,
	onSearchChange,
}: CalendarProps) {
	const { t, i18n } = useTranslation();
	const { formatMonthYear, formatWeekday, formatDayMonth } = useDateFormatter();
	const navigate = useNavigate();
	const isMobile = useIsMobile();
	const isMonth = view === "month";
	const isLanes = view === "resources";
	/** Days shown side by side: one in the resources view */
	const visibleDays = isLanes ? 1 : days;
	// The month view always shows the whole month containing the start date
	const start = useMemo(() => {
		const date = parseLocalDate(startStr);
		return isMonth ? startOfMonth(date) : date;
	}, [startStr, isMonth]);
	const [hourHeight, setHourHeight] = useState(readStoredHourHeight);

	const handleHourHeightChange = (next: HourHeight) => {
		setHourHeight(next);
		try {
			localStorage.setItem(HOUR_HEIGHT_STORAGE_KEY, String(next));
		} catch {
			// Not persisting is fine; it just resets on reload
		}
	};

	const [groupBy, setGroupBy] = useState(readStoredGroupBy);

	const handleGroupByChange = (next: CalendarGroupBy) => {
		setGroupBy(next);
		try {
			localStorage.setItem(GROUP_BY_STORAGE_KEY, next);
		} catch {
			// Not persisting is fine; it just resets on reload
		}
	};

	/** Steps through the row heights, from compact to roomy and back */
	const cycleHourHeight = () => {
		const index = HOUR_HEIGHTS.indexOf(hourHeight);
		handleHourHeightChange(HOUR_HEIGHTS[(index + 1) % HOUR_HEIGHTS.length]);
	};
	const HourHeightIcon = HOUR_HEIGHT_ICONS[hourHeight];
	const hourHeightNames: Record<HourHeight, string> = {
		3: t("tiivis", "Tiivis"),
		5: t("normaali", "Normaali"),
		7: t("vlj", "Väljä"),
	};
	const hourHeightLabel = `${t("tuntirivinKorkeus", "Tuntirivin korkeus")}: ${hourHeightNames[hourHeight]}`;

	const { data: resources, isLoading: loadingResources } = useResources();
	const { data: collections } = useCollections();
	const { isAdmin } = useIsAdmin();

	const grouping = useMemo(
		() =>
			eventGrouping(groupBy, resources?.map((r) => r.id) ?? [], i18n.language),
		[groupBy, resources, i18n.language],
	);

	const activeResourceIds = useMemo(() => {
		// An explicit empty selection ("none") shows nothing; only a missing one means all
		if (selectedResourceIds) return selectedResourceIds;
		return resources?.map((r) => r.id) || [];
	}, [selectedResourceIds, resources]);

	useEffect(() => {
		if (resources && selectedResourceIds === undefined) {
			onSearchChange({ resources: resources.map((r) => r.id) });
		}
	}, [resources, selectedResourceIds, onSearchChange]);

	// Exactly the visible days, in local time; the month grid also shows the edges of its neighbours
	const { startISO: startDateISO, endISO: endDateISO } = useMemo(() => {
		const visible = isMonth
			? monthGridRange(start)
			: { start, days: visibleDays };
		return localDayRangeISO(
			visible.start,
			addDays(visible.start, visible.days - 1),
		);
	}, [start, visibleDays, isMonth]);

	const { data: reservations, isLoading: loadingReservations } =
		useReservations({
			startDate: startDateISO,
			endDate: endDateISO,
		});

	const { data: restrictions, isLoading: loadingRestrictions } =
		useRestrictions({
			start_date: startDateISO,
			end_date: endDateISO,
		});

	const { data: reservableBlocks, isLoading: loadingBlocks } =
		useReservableBlocks({
			start_date: startDateISO,
			end_date: endDateISO,
		});

	/** Steps back or forward by the shown range: a whole month, or the number of days */
	const moveStart = (direction: 1 | -1) => {
		const next = isMonth
			? new Date(start.getFullYear(), start.getMonth() + direction, 1)
			: addDays(start, visibleDays * direction);
		onSearchChange({ start: formatYYYYMMDD(next) });
	};

	const handleViewChange = (nextView: CalendarViewMode) => {
		if (nextView === view) return;
		if (nextView === "month") {
			onSearchChange({
				view: "month",
				start: formatYYYYMMDD(startOfMonth(start)),
			});
			return;
		}
		// Stay on today when it is in view (this month, or one of the shown days), else on the start
		const today = new Date();
		const todayInView = isMonth
			? today.getFullYear() === start.getFullYear() &&
				today.getMonth() === start.getMonth()
			: todayColumnIndex(start, visibleDays, today) !== -1;
		const dayStart = todayInView ? today : start;
		onSearchChange({
			view: nextView,
			start: formatYYYYMMDD(
				nextView === "days" && days === 7 ? startOfWeek(dayStart) : dayStart,
			),
		});
	};

	const handleDaysChange = (newDays: number) => {
		if (newDays === 7) {
			onSearchChange({ days: 7, start: formatYYYYMMDD(startOfWeek(start)) });
		} else {
			onSearchChange({ days: newDays, start: formatYYYYMMDD(start) });
		}
	};

	/** Jumps to the period containing today, keeping the current view and length */
	const goToToday = () => {
		const today = new Date();
		onSearchChange({
			start: formatYYYYMMDD(
				isMonth
					? startOfMonth(today)
					: visibleDays === 7
						? startOfWeek(today)
						: today,
			),
		});
	};

	const handleDayClick = (date: Date) => {
		onSearchChange({ view: "days", days: 1, start: formatYYYYMMDD(date) });
	};

	/**
	 * Whether the user can book a resource at a freely picked time: blocks-only resources
	 * take only whole blocks, and restricted ones only granted groups (admins excepted)
	 */
	const canBookSlot = (resourceId: string) => {
		if (isAdmin) return true;
		const res = resources?.find((r) => r.id === resourceId);
		return !res?.blocks_only && res?.can_reserve !== false;
	};

	/** Opens the booking form at the picked hour, for the given resources (or none picked yet) */
	const openBookingForm = (
		resourceIds: string[],
		startTime: string,
		endTime: string,
	) => {
		// A single resource's default duration replaces the grid's one-hour slot
		const defaultMinutes = resolveDefaultDuration(
			resources?.filter((r) => resourceIds.includes(r.id)) ?? [],
		);
		navigate({
			to: "/reservations/create",
			search: {
				start_time: startTime,
				end_time: defaultMinutes
					? addMinutes(startTime, defaultMinutes)
					: endTime,
				resource_ids: resourceIds,
			},
		});
	};

	const handleSlotDoubleClick = (startTime: string, endTime: string) => {
		const slotResourceIds = activeResourceIds.filter(canBookSlot);
		openBookingForm(
			slotResourceIds.length > 1 ? [] : slotResourceIds,
			startTime,
			endTime,
		);
	};

	const calendarEvents = useMemo(
		() =>
			resources
				? buildCalendarEvents({
						reservations,
						restrictions,
						blocks: reservableBlocks,
						resources,
						activeResourceIds,
						perResource: isLanes,
					})
				: [],
		[
			reservations,
			restrictions,
			reservableBlocks,
			resources,
			activeResourceIds,
			isLanes,
		],
	);

	// The resources view's lanes: the selected resources, by collection like the filter
	const laneResources = useMemo(() => {
		if (!resources) return [];
		const selected = new Set(activeResourceIds);
		return groupResources(resources, collections ?? [])
			.flatMap((group) => group.resources)
			.filter((r) => selected.has(r.id));
	}, [resources, collections, activeResourceIds]);

	if (
		loadingResources ||
		loadingReservations ||
		loadingRestrictions ||
		loadingBlocks
	) {
		return (
			<div className="p-8 flex items-center justify-center gap-2 text-stone-500">
				<Loader2 className="animate-spin" size={18} />
				<span>{t("ladataanKalenteria", "Ladataan kalenteria...")}</span>
			</div>
		);
	}

	return (
		<div className="flex flex-col gap-3 h-full min-h-0 min-w-0 w-full">
			<PageHeader
				title={t("kalenteri", "Kalenteri")}
				actions={
					<Button asChild size="md" className="gap-1.5 shrink-0">
						<Link to="/reservations/create">
							<Plus size={16} />
							<span>{t("uusiVaraus", "Uusi varaus")}</span>
						</Link>
					</Button>
				}
			/>

			{/* Date navigation, then view / length / density, then the resource filter on the right */}
			<FilterBar
				className="shrink-0 gap-x-3"
				actions={
					<ResourceFilter
						resources={resources ?? []}
						collections={collections ?? []}
						selectedIds={activeResourceIds}
						onChange={(ids) => onSearchChange({ resources: ids })}
					/>
				}
			>
				<div className="flex w-full items-center gap-1 md:w-auto">
					<Button
						variant="outline"
						size="iconSm"
						onClick={() => moveStart(-1)}
						aria-label={t("edellinenJakso", "Edellinen jakso")}
						title={t("edellinenJakso", "Edellinen jakso")}
					>
						<ChevronLeft size={16} />
					</Button>

					<DateInput
						size="sm"
						aria-label={t("jaksonAlku", "Jakson alku")}
						value={formatYYYYMMDD(start)}
						// The input value is already YYYY-MM-DD; valueAsDate would be UTC midnight
						onChange={(e) =>
							e.target.value && onSearchChange({ start: e.target.value })
						}
						className="w-auto min-w-0 tabular-nums"
					/>

					<Button
						variant="outline"
						size="iconSm"
						onClick={() => moveStart(1)}
						aria-label={t("seuraavaJakso", "Seuraava jakso")}
						title={t("seuraavaJakso", "Seuraava jakso")}
					>
						<ChevronRight size={16} />
					</Button>

					<Button
						variant="outline"
						size="sm"
						className="ml-auto md:ml-0"
						onClick={goToToday}
					>
						{t("tnn", "Tänään")}
					</Button>
				</div>

				<div className="flex w-full flex-wrap items-center gap-2 md:w-auto">
					<SegmentedControl
						aria-label={t("nkym", "Näkymä")}
						value={view}
						onChange={handleViewChange}
						options={[
							{ value: "days", label: t("pivt", "Päivät") },
							{ value: "resources", label: t("resurssit", "Resurssit") },
							{ value: "month", label: t("kuukausi", "Kuukausi") },
						]}
					/>

					{isMonth ? (
						<span className="ml-1 truncate text-sm font-semibold capitalize">
							{formatMonthYear(start)}
						</span>
					) : (
						<>
							{isLanes ? (
								<span className="ml-1 hidden truncate text-sm font-semibold tabular-nums first-letter:uppercase sm:inline">
									{formatWeekday(start)} {formatDayMonth(start)}
								</span>
							) : (
								<Select
									id="calendar-days"
									size="sm"
									wrapperClassName="w-auto"
									aria-label={t("jaksonPituus", "Jakson pituus")}
									value={days}
									onChange={(e) => handleDaysChange(Number(e.target.value))}
								>
									<option value={1}>{t("1Piv", "1 päivä")}</option>
									<option value={3}>{t("3Piv", "3 päivää")}</option>
									<option value={5}>{t("5Piv", "5 päivää")}</option>
									<option value={7}>{t("1Viikko", "1 viikko")}</option>
								</Select>
							)}

							<Button
								variant="outline"
								size="sm"
								className="gap-1.5"
								onClick={cycleHourHeight}
								aria-label={hourHeightLabel}
								title={hourHeightLabel}
							>
								<HourHeightIcon size={16} />
								<span className="hidden lg:inline">
									{hourHeightNames[hourHeight]}
								</span>
							</Button>

							{!isLanes && (
								<Select
									id="calendar-group-by"
									size="sm"
									wrapperClassName="w-auto"
									aria-label={t("ryhmittely", "Ryhmittely")}
									title={t("ryhmittely", "Ryhmittely")}
									value={groupBy}
									onChange={(e) =>
										handleGroupByChange(e.target.value as CalendarGroupBy)
									}
								>
									<option value="resource">{t("resurssi", "Resurssi")}</option>
									<option value="booker">{t("varaaja", "Varaaja")}</option>
									<option value="time">{t("aika", "Aika")}</option>
								</Select>
							)}
						</>
					)}
				</div>
			</FilterBar>

			{activeResourceIds.length === 0 && (
				<p className="shrink-0 text-sm text-ink-muted">
					{t(
						"kalenteriEiValittujaResursseja",
						"Ei resursseja valittuna. Valitse näytettävät resurssit Resurssit-valikosta.",
					)}
				</p>
			)}

			{/* Main Calendar View */}
			{isMonth ? (
				isMobile ? (
					<AgendaView monthStart={start} events={calendarEvents} />
				) : (
					<MonthView
						monthStart={start}
						events={calendarEvents}
						onDayClick={handleDayClick}
					/>
				)
			) : isLanes ? (
				<ResourceDayView
					day={start}
					resources={laneResources}
					hourHeightRem={hourHeight}
					events={calendarEvents}
					canBook={canBookSlot}
					onSlot={(resourceId, startTime, endTime) =>
						openBookingForm([resourceId], startTime, endTime)
					}
				/>
			) : (
				<WeekView
					start={start}
					days={days}
					hourHeightRem={hourHeight}
					events={calendarEvents}
					grouping={grouping}
					onSlotDoubleClick={handleSlotDoubleClick}
				/>
			)}

			<CalendarLegend showSlots={!isMonth} />
		</div>
	);
}

/**
 * Explains the states that differ by border style and icon: pending, free block, restriction.
 * Resource colours are not in the legend: the chips above name them and every event shows its
 * resource name (or its initial in short events, plus the tooltip).
 */
function CalendarLegend({ showSlots }: { showSlots: boolean }) {
	const { t } = useTranslation();
	const swatch =
		"inline-flex h-4 w-6 shrink-0 items-center justify-center rounded-xs border";
	return (
		<ul
			aria-label={t("selite", "Selite")}
			className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 text-xs text-stone-600 dark:text-stone-400"
		>
			<li className="flex items-center gap-1.5">
				<span
					aria-hidden="true"
					className={cn(
						swatch,
						"border-dashed border-purple-500 bg-purple-50 text-purple-700 dark:bg-purple-950/40 dark:text-purple-300",
					)}
				>
					<Clock size={10} />
				</span>
				{t("odottaaVahvistusta", "Odottaa vahvistusta")}
			</li>
			{showSlots && (
				<>
					<li className="flex items-center gap-1.5">
						<span
							aria-hidden="true"
							className={cn(
								swatch,
								"border-dashed border-emerald-500 bg-emerald-50 text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300",
							)}
						>
							<CalendarCheck size={10} />
						</span>
						{t("vapaaVarausjakso", "Vapaa varausjakso")}
					</li>
					<li className="flex items-center gap-1.5">
						<span
							aria-hidden="true"
							className={cn(
								swatch,
								"border-amber-500 bg-amber-100 text-amber-800 dark:bg-amber-950/80 dark:text-amber-300",
							)}
						>
							<AlertOctagon size={10} />
						</span>
						{t("rajoitus", "Rajoitus")}
					</li>
				</>
			)}
		</ul>
	);
}
