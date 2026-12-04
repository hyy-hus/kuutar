import { Link } from "@tanstack/react-router";
import {
	AlertTriangle,
	Check,
	ChevronRight,
	Printer,
	RotateCcw,
	X,
} from "lucide-react";
import { Fragment, type ReactNode, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { CancelReservationDialog } from "#/components/CancelReservationDialog";
import { Chip } from "#/components/Chip";
import { ConflictChip, type ConflictItem } from "#/components/ConflictChip";
import { OutlookBadge } from "#/components/OutlookBadge";
import { StatusChip } from "#/components/StatusChip";
import type {
	ReservationStatus,
	ReservationWithOccurrences,
} from "#/hooks/useReservations";
import { cn } from "#/utils/cn";
import { formatYYYYMMDD, useDateFormatter } from "#/utils/date";
import { reservationsOverlap } from "#/utils/reservationConflicts";

/*
 * Reservation rows for the admin pages: the approval queue and the schedule. The table
 * stacks into cards below the container's 4xl width and can group rows under day headers.
 */

export const firstStart = (r: ReservationWithOccurrences) =>
	r.occurrences?.[0]?.start_time
		? new Date(r.occurrences[0].start_time).getTime()
		: Number.MAX_SAFE_INTEGER;

/** Orders reservations by their first occurrence; ones without times go last */
export const sortByDateAsc = (
	a: ReservationWithOccurrences,
	b: ReservationWithOccurrences,
) => firstStart(a) - firstStart(b);

/** Oldest request first: the ones that have waited longest */
export const sortByCreatedAsc = (
	a: ReservationWithOccurrences,
	b: ReservationWithOccurrences,
) => new Date(a.created_at).getTime() - new Date(b.created_at).getTime();

/** Pending requests can be approved/rejected one by one unless a round or Outlook decides them */
export const isDecidableHere = (r: ReservationWithOccurrences) =>
	r.status === "pending" && !r.round_id && r.source !== "outlook";

function AdminReservationRow({
	reservationWithOcc,
	resourceMap,
	onStatusChange,
	onMarkPrinted,
	isUpdating,
	conflictSource,
	onConflictSourceChange,
	selectable,
	selected,
	onToggleSelected,
	conflictItems,
	decidable,
}: {
	reservationWithOcc: ReservationWithOccurrences;
	resourceMap: Map<string, string>;
	onStatusChange: (status: ReservationStatus) => void;
	onMarkPrinted: (id: string) => Promise<void>;
	isUpdating: boolean;
	conflictSource: ReservationWithOccurrences | null;
	onConflictSourceChange: (res: ReservationWithOccurrences | null) => void;
	/** Shows the checkbox column; the checkbox itself is only enabled for decidable rows */
	selectable: boolean;
	selected: boolean;
	onToggleSelected: () => void;
	/** What this pending reservation clashes with (empty for none) */
	conflictItems: ConflictItem[];
	/** May decide and print it: an admin, or a moderator of every resource in it */
	decidable: boolean;
}) {
	const { t } = useTranslation();
	const { formatDateTime, formatRange } = useDateFormatter();
	const occurrences = reservationWithOcc.occurrences ?? [];
	const firstOccurrence = occurrences[0];
	const isPending = reservationWithOcc.status === "pending";
	const isOutlook = reservationWithOcc.source === "outlook";
	// Decided by the round's allocation, never approved one by one
	const isRoundApplication = isPending && Boolean(reservationWithOcc.round_id);
	const canSelect = decidable && isDecidableHere(reservationWithOcc);

	const isConflictSource = conflictSource?.id === reservationWithOcc.id;

	// Gather resource names reserved by this item
	const resourceNames = useMemo(() => {
		const names = occurrences
			.map((occ) => resourceMap.get(occ.resource_id))
			.filter(Boolean);
		return Array.from(new Set(names)).join(", ");
	}, [occurrences, resourceMap]);

	// Highlighted while another row's conflict chip is open
	const isConflict =
		conflictSource !== null &&
		!isConflictSource &&
		reservationsOverlap(conflictSource, reservationWithOcc);

	const handlePrintSingle = async () => {
		// Opened before the request, while the click still counts as the user's action;
		// browsers block a window opened after an await
		window.open(
			`/contracts/batch-print?reservation_ids=${reservationWithOcc.id}`,
			"_blank",
		);
		await onMarkPrinted(reservationWithOcc.id);
	};

	const createdText = formatDateTime(reservationWithOcc.created_at);
	const updatedText = formatDateTime(reservationWithOcc.updated_at);
	const timeSpan = firstOccurrence
		? formatRange(firstOccurrence.start_time, firstOccurrence.end_time)
		: null;

	return (
		<tr
			className={cn(
				"relative flex flex-col gap-1 border-b border-stone-200 p-3 text-sm transition-colors last:border-b-0 @4xl:table-row @4xl:p-0 dark:border-stone-800",
				// Conflicting target rows: soft red background while a conflict chip is open
				isConflict &&
					"bg-red-100 shadow-[inset_0_0_0_1px_var(--color-red-500)] dark:bg-red-950/60",
				isConflictSource &&
					"bg-amber-100 shadow-[inset_0_0_0_1px_var(--color-amber-500)] dark:bg-amber-900/40",
			)}
		>
			{selectable && (
				<td className="absolute right-3 top-3 @4xl:static @4xl:table-cell @4xl:w-10 @4xl:px-3 @4xl:py-2 @4xl:align-top">
					{canSelect && (
						<input
							type="checkbox"
							checked={selected}
							onChange={onToggleSelected}
							aria-label={t("valitseVaraus", "Valitse varaus {{title}}", {
								title: reservationWithOcc.title,
							})}
							className="mt-1 size-4 cursor-pointer accent-stone-900 dark:accent-stone-100"
						/>
					)}
				</td>
			)}

			{/* Reservation title, requester and meta */}
			<td className="block min-w-0 pr-8 @4xl:table-cell @4xl:min-w-[220px] @4xl:max-w-xl @4xl:px-3 @4xl:py-2 @4xl:pr-3 @4xl:align-top">
				<div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
					<Link
						to="/reservations/$id"
						params={{ id: reservationWithOcc.id }}
						title={reservationWithOcc.title}
						className="focus-ring max-w-[18rem] truncate font-bold text-stone-900 hover:underline dark:text-stone-100"
					>
						{reservationWithOcc.title}
					</Link>

					{isOutlook && <OutlookBadge />}

					{reservationWithOcc.contract_printed_at && (
						<span
							title={t("tulostettuPvm", "Sopimus tulostettu {{date}}", {
								date: formatDateTime(reservationWithOcc.contract_printed_at),
							})}
						>
							<StatusChip variant="neutral" icon={Printer}>
								{t("tulostettu", "Tulostettu")}
							</StatusChip>
						</span>
					)}

					{reservationWithOcc.round_id && (
						<Link
							to="/admin/rounds/$id"
							params={{ id: reservationWithOcc.round_id }}
							title={t("varauskierros", "Varauskierros")}
							className="focus-ring"
						>
							<Chip>
								{reservationWithOcc.round_name}
								{reservationWithOcc.round_priority
									? ` · #${reservationWithOcc.round_priority}`
									: ""}
							</Chip>
						</Link>
					)}
				</div>
				{reservationWithOcc.user_name && (
					<p
						title={
							reservationWithOcc.user_email
								? `${reservationWithOcc.user_name} (${reservationWithOcc.user_email})`
								: reservationWithOcc.user_name
						}
						className="truncate text-xs text-stone-600 dark:text-stone-400"
					>
						{reservationWithOcc.user_name}
					</p>
				)}
				<p className="text-xs text-stone-600 tabular-nums dark:text-stone-400">
					{t("luotuPvm", "Luotu {{date}}", { date: createdText })}
					{updatedText !== createdText &&
						` · ${t("muokattuPvm", "Muokattu {{date}}", { date: updatedText })}`}
				</p>
			</td>

			{/* Resource */}
			<td className="block @4xl:table-cell @4xl:min-w-[120px] @4xl:px-3 @4xl:py-2 @4xl:align-top">
				{resourceNames ? (
					<span className="line-clamp-2">{resourceNames}</span>
				) : (
					<span className="text-stone-500">{"—"}</span>
				)}
			</td>

			{/* Time; the conflict chip highlights overlapping reservations on the same resource */}
			<td className="block @4xl:table-cell @4xl:px-3 @4xl:py-2 @4xl:align-top">
				{timeSpan ? (
					<div className="space-y-1">
						<span
							className={cn(
								"inline-flex items-center gap-1 tabular-nums @4xl:whitespace-nowrap",
								isConflict && "font-bold text-red-800 dark:text-red-300",
							)}
						>
							{isConflict && (
								<AlertTriangle
									size={14}
									aria-hidden="true"
									className="shrink-0"
								/>
							)}
							{timeSpan}
						</span>
						{occurrences.length > 1 && (
							<p className="text-xs text-stone-600 dark:text-stone-400">
								{t("lisaaAikojaMaara", "+{{count}} muuta aikaa", {
									count: occurrences.length - 1,
								})}
							</p>
						)}
						{conflictItems.length > 0 && (
							<div>
								<ConflictChip
									conflicts={conflictItems}
									onActiveChange={(active) =>
										onConflictSourceChange(active ? reservationWithOcc : null)
									}
								/>
							</div>
						)}
					</div>
				) : (
					<span className="text-xs text-stone-600 dark:text-stone-400">
						{t("eiTiettyjAikoja", "Ei tiettyjä aikoja")}
					</span>
				)}
			</td>

			{/* Actions */}
			<td className="block @4xl:table-cell @4xl:whitespace-nowrap @4xl:px-3 @4xl:py-2 @4xl:text-right @4xl:align-top">
				{!decidable ? (
					<p className="text-xs text-stone-600 @4xl:max-w-48 @4xl:text-right @4xl:whitespace-normal dark:text-stone-400">
						{t(
							"sisaltaaMuitaResursseja",
							"Sisältää resursseja, joita et moderoi",
						)}
					</p>
				) : (
					<div className="flex items-center justify-end gap-2">
						<Button
							variant="ghost"
							size="iconSm"
							onClick={handlePrintSingle}
							aria-label={t("tulostaSopimukset", "Tulosta sopimukset")}
							title={t("tulostaSopimukset", "Tulosta sopimukset")}
						>
							<Printer size={16} />
						</Button>

						{isOutlook ? null : isRoundApplication ? (
							<Button variant="outline" size="sm" asChild>
								<Link
									to="/admin/rounds/$id"
									params={{ id: reservationWithOcc.round_id ?? "" }}
								>
									{t("kasitteleKierroksella", "Käsittele kierroksella")}
								</Link>
							</Button>
						) : isPending ? (
							<>
								<CancelReservationDialog
									reservationId={reservationWithOcc.id}
									reservationTitle={reservationWithOcc.title}
									trigger={
										<Button variant="ghost" size="sm" disabled={isUpdating}>
											<X size={14} aria-hidden="true" />
											{t("hylk", "Hylkää")}
										</Button>
									}
								/>
								<Button
									variant="outline"
									size="sm"
									disabled={isUpdating}
									onClick={() =>
										onStatusChange("confirmed" as ReservationStatus)
									}
								>
									<Check size={14} aria-hidden="true" />
									{t("hyvksy", "Hyväksy")}
								</Button>
							</>
						) : (
							<Button
								variant="outline"
								size="sm"
								disabled={isUpdating}
								onClick={() => onStatusChange("pending" as ReservationStatus)}
							>
								<RotateCcw size={14} aria-hidden="true" />
								{t("palautaOdottavaksi", "Palauta odottavaksi")}
							</Button>
						)}
					</div>
				)}
			</td>
		</tr>
	);
}

export interface ReservationTableProps {
	rows: ReservationWithOccurrences[];
	resourceMap: Map<string, string>;
	onStatusChange: (id: string, status: ReservationStatus) => void;
	onMarkPrinted: (id: string) => Promise<void>;
	isUpdating: boolean;
	conflictSource: ReservationWithOccurrences | null;
	onConflictSourceChange: (res: ReservationWithOccurrences | null) => void;
	/** Shows the checkbox column */
	selectable: boolean;
	selectedIds?: Set<string>;
	onToggleSelected?: (id: string) => void;
	/** Header checkbox for the select column */
	selectAll?: ReactNode;
	/** Conflict details per reservation id (pending rows only) */
	conflicts?: Map<string, ConflictItem[]>;
	/** Inserts a sticky day header before the first row of each day (rows must be time-sorted) */
	groupByDay?: boolean;
	/** Whether the viewer may decide a row (default: yes, for admins) */
	canDecide?: (row: ReservationWithOccurrences) => boolean;
}

/** Local-day key and label of a reservation's first occurrence */
const dayKey = (r: ReservationWithOccurrences) => {
	const start = r.occurrences?.[0]?.start_time;
	return start ? formatYYYYMMDD(new Date(start)) : "none";
};

/**
 * Table with header row; the same layout for pending, confirmed and cancelled reservations.
 * Below `md` the rows stack as cards. No inner scroll container: the page scrolls, so the
 * header (and day headers) can stick to the top of the scroll area.
 */
export function ReservationTable({
	rows,
	onStatusChange,
	selectedIds,
	onToggleSelected,
	selectAll,
	selectable,
	conflicts,
	groupByDay,
	canDecide = () => true,
	...rowProps
}: ReservationTableProps) {
	const { t } = useTranslation();
	const { formatWeekday, formatDayMonth } = useDateFormatter();
	const columns = selectable ? 5 : 4;
	return (
		<table className="block w-full border-collapse text-left @4xl:table">
			<thead className="hidden @4xl:table-header-group">
				<tr className="font-mono text-xs uppercase tracking-wider text-stone-600 dark:text-stone-400 [&>th]:sticky [&>th]:top-0 [&>th]:z-20 [&>th]:border-y [&>th]:border-stone-300 [&>th]:bg-stone-100 dark:[&>th]:border-stone-700 dark:[&>th]:bg-stone-800">
					{selectable && (
						<th className="h-8 w-10 px-3 py-2 font-normal">{selectAll}</th>
					)}
					<th className="h-8 px-3 py-2 font-normal">
						{t("varausSarake", "Varaus")}
					</th>
					<th className="h-8 px-3 py-2 font-normal">
						{t("resurssi", "Resurssi")}
					</th>
					<th className="h-8 px-3 py-2 font-normal">{t("aika", "Aika")}</th>
					<th className="h-8 px-3 py-2 text-right font-normal">
						{t("toiminnot", "Toiminnot")}
					</th>
				</tr>
			</thead>
			<tbody className="block @4xl:table-row-group">
				{rows.map((res, i) => {
					const key = dayKey(res);
					const showDay =
						groupByDay && (i === 0 || dayKey(rows[i - 1]) !== key);
					const start = res.occurrences?.[0]?.start_time;
					return (
						// A reservation can be listed once per occurrence (the schedule does this)
						<Fragment key={`${res.id}:${res.occurrences?.[0]?.id ?? ""}`}>
							{showDay && (
								<tr className="block @4xl:table-row">
									<th
										colSpan={columns}
										scope="colgroup"
										className="sticky top-0 z-10 block border-b border-stone-300 bg-stone-200 px-3 py-1 text-left text-xs font-semibold text-stone-800 first-letter:uppercase @4xl:top-8 @4xl:table-cell dark:border-stone-700 dark:bg-stone-800 dark:text-stone-200"
									>
										{start
											? `${formatWeekday(start)} ${formatDayMonth(start)}`
											: t("eiTiettyjAikoja", "Ei tiettyjä aikoja")}
									</th>
								</tr>
							)}
							<AdminReservationRow
								reservationWithOcc={res}
								onStatusChange={(s) => onStatusChange(res.id, s)}
								selectable={selectable}
								selected={selectedIds?.has(res.id) ?? false}
								onToggleSelected={() => onToggleSelected?.(res.id)}
								decidable={canDecide(res)}
								conflictItems={conflicts?.get(res.id) ?? []}
								{...rowProps}
							/>
						</Fragment>
					);
				})}
			</tbody>
		</table>
	);
}

/** Collapsed-by-default section for the already decided reservations */
export function HistorySection({
	title,
	count,
	emptyText,
	children,
}: {
	title: string;
	/** Shown as "(n)" after the title; without it the title carries the count itself */
	count?: number;
	/** Shown instead of the content when `count` is 0 */
	emptyText?: string;
	children: ReactNode;
}) {
	return (
		<details className="group overflow-hidden rounded-md border border-stone-300 bg-stone-50 dark:border-stone-700 dark:bg-stone-900">
			<summary className="focus-ring flex cursor-pointer list-none items-center gap-2 px-4 py-3 text-lg font-semibold text-stone-900 hover:bg-stone-100 dark:text-stone-100 dark:hover:bg-stone-800 [&::-webkit-details-marker]:hidden">
				<ChevronRight
					size={18}
					aria-hidden="true"
					className="shrink-0 transition-transform group-open:rotate-90"
				/>
				{title}
				{count !== undefined && ` (${count})`}
			</summary>
			{count === undefined || count > 0 ? (
				children
			) : (
				<p className="px-4 pb-4 text-sm text-stone-600 dark:text-stone-400">
					{emptyText}
				</p>
			)}
		</details>
	);
}
