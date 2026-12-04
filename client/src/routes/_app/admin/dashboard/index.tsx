import { createFileRoute, Link } from "@tanstack/react-router";
import {
	AlertTriangle,
	CalendarRange,
	Check,
	Clock,
	FileJson,
	Loader2,
	X,
} from "lucide-react";
import { Dialog } from "radix-ui";
import { type ReactNode, useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	HistorySection,
	isDecidableHere,
	ReservationTable,
	sortByCreatedAsc,
	sortByDateAsc,
} from "#/components/AdminReservationTable";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { ToggleChip } from "#/components/Chip";
import type { ConflictItem } from "#/components/ConflictChip";
import { EmptyState } from "#/components/EmptyState";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { ResourceFilterField } from "#/components/ResourceFilterField";
import { Select } from "#/components/Select";
import { StatusChip } from "#/components/StatusChip";
import { Textarea } from "#/components/Textarea";
import { useModeration } from "#/hooks/useAuth";
import {
	type ReservationStatus,
	type ReservationWithOccurrences,
	useCancelReservation,
	useEndedPending,
	usePendingQueue,
	useReservationsInChunks,
	useUpdateReservation,
} from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { requireStaffGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";
import {
	findConflicts,
	overlappingOccurrence,
} from "#/utils/reservationConflicts";
import { parseResourceList, touchesResources } from "#/utils/resourceSearch";

export interface AdminDashboardSearch {
	/** Selected resource ids; missing means all */
	resources?: string[];
}

type PendingSort = "time" | "created";

const MAX_REASON_LENGTH = 500;
/** Pending rows shown before "Show more" */
const PAGE_SIZE = 25;

/** Latest end time among the reservations' occurrences, or null without any */
function lastEnd(reservations: ReservationWithOccurrences[]): Date | null {
	let max = 0;
	for (const r of reservations) {
		for (const o of r.occurrences ?? []) {
			max = Math.max(max, new Date(o.end_time).getTime());
		}
	}
	return max > 0 ? new Date(max) : null;
}

export const Route = createFileRoute("/_app/admin/dashboard/")({
	beforeLoad: async ({ context }) => {
		await requireStaffGuard(context);
	},
	validateSearch: (search: Record<string, unknown>): AdminDashboardSearch => ({
		resources: parseResourceList(search.resources, search.resource_id),
	}),
	component: AdminDashboardPage,
});

/** Rejects (cancels) all given reservations one by one with a shared optional reason */
function BulkRejectDialog({
	count,
	onConfirm,
	busy,
	trigger,
}: {
	count: number;
	onConfirm: (reason: string) => Promise<void>;
	busy: boolean;
	trigger: ReactNode;
}) {
	const { t } = useTranslation();
	const [open, setOpen] = useState(false);
	const [reason, setReason] = useState("");
	const reasonId = useId();

	const handleConfirm = async () => {
		await onConfirm(reason);
		setOpen(false);
		setReason("");
	};

	return (
		<Dialog.Root open={open} onOpenChange={setOpen}>
			<Dialog.Trigger asChild>{trigger}</Dialog.Trigger>
			<Dialog.Portal>
				<Dialog.Overlay className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs" />
				<Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[calc(100vw-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 space-y-4 rounded-md border border-stone-300 bg-stone-50 p-5 shadow-xl focus:outline-none dark:border-stone-700 dark:bg-stone-900">
					<div className="space-y-1">
						<Dialog.Title className="text-base font-bold text-stone-900 dark:text-stone-100">
							{t("hylkaaValitutOtsikko", "Hylkää valitut varaukset")}
						</Dialog.Title>
						<Dialog.Description className="text-sm text-stone-600 dark:text-stone-400">
							{t(
								"hylkaaValitutKuvaus",
								"Haluatko varmasti hylätä {{count}} varausta? Varaukset vapautuvat ja varaajille lähetetään ilmoitus.",
								{ count },
							)}
						</Dialog.Description>
					</div>

					<div className="space-y-1">
						<label
							htmlFor={reasonId}
							className="text-sm font-medium text-stone-800 dark:text-stone-200"
						>
							{t("peruutuksenSyyValinnainen", "Peruutuksen syy (valinnainen)")}
						</label>
						<Textarea
							id={reasonId}
							value={reason}
							onChange={(e) => setReason(e.target.value)}
							maxLength={MAX_REASON_LENGTH}
							rows={3}
						/>
					</div>

					<div className="flex justify-end gap-2">
						<Dialog.Close asChild>
							<Button variant="outline" disabled={busy}>
								{t("cancel", "Peruuta")}
							</Button>
						</Dialog.Close>
						<Button variant="danger" onClick={handleConfirm} disabled={busy}>
							{busy && <Loader2 size={16} className="animate-spin" />}
							{t("hylkaaValitut", "Hylkää valitut")}
						</Button>
					</div>
				</Dialog.Content>
			</Dialog.Portal>
		</Dialog.Root>
	);
}

/**
 * The approval queue: every pending request from now on, however far ahead. Confirmed and
 * cancelled reservations, and printing for a week or month, are on the schedule page.
 */
function AdminDashboardPage() {
	const { t } = useTranslation();
	const { formatDayMonth, formatTime, formatRange } = useDateFormatter();
	const search = Route.useSearch();
	const navigate = Route.useNavigate();

	const [conflictSource, setConflictSource] =
		useState<ReservationWithOccurrences | null>(null);
	const [pendingSort, setPendingSort] = useState<PendingSort>("time");
	const [onlyConflicts, setOnlyConflicts] = useState(false);
	const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
	const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
	const [bulkBusy, setBulkBusy] = useState(false);
	const [bulkError, setBulkError] = useState<string | null>(null);

	const { data: resources } = useResources();
	const { isAdmin, moderatedIds, canDecide } = useModeration();
	const updateReservation = useUpdateReservation();
	const cancelReservation = useCancelReservation();

	const resourceMap = useMemo(() => {
		return new Map(resources?.map((r) => [r.id, r.name]) || []);
	}, [resources]);

	const selectedResources = search.resources;

	const { data: queue, isLoading, isError } = usePendingQueue();
	// Requests whose time has passed without a decision, to clean up
	const { data: ended } = useEndedPending();
	const endedPending = useMemo(
		() =>
			(ended ?? [])
				.filter((r) => !r.round_id)
				.filter((r) => touchesResources(r.occurrences, selectedResources))
				.sort(sortByDateAsc),
		[ended, selectedResources],
	);

	// Confirmed reservations over the span the requests cover, for the conflict check
	const [now] = useState(() => new Date());
	const queueEnd = useMemo(() => lastEnd(queue ?? []), [queue]);
	const confirmed = useReservationsInChunks({
		start: now,
		end: queueEnd,
		status: "confirmed",
	});

	const pendingReservations = useMemo(
		() =>
			(queue ?? [])
				// Round applications are handled on the round page, not here
				.filter((r) => !r.round_id)
				.filter((r) => touchesResources(r.occurrences, selectedResources))
				.sort(pendingSort === "time" ? sortByDateAsc : sortByCreatedAsc),
		[queue, selectedResources, pendingSort],
	);

	// Which pending reservations clash with another live one, and with what
	const conflictsById = useMemo(
		() =>
			findConflicts(pendingReservations, [...(queue ?? []), ...confirmed.data]),
		[pendingReservations, queue, confirmed.data],
	);
	const conflictItems = useMemo(() => {
		const byId = new Map<string, ConflictItem[]>();
		for (const r of pendingReservations) {
			const others = conflictsById.get(r.id);
			if (!others) continue;
			byId.set(
				r.id,
				others.map((o) => {
					const occ = overlappingOccurrence(r, o);
					return {
						id: o.id,
						title: o.title,
						resource: occ ? (resourceMap.get(occ.resource_id) ?? "") : "",
						time: occ ? formatRange(occ.start_time, occ.end_time) : "",
					};
				}),
			);
		}
		return byId;
	}, [pendingReservations, conflictsById, resourceMap, formatRange]);

	const filteredPending = useMemo(
		() =>
			onlyConflicts
				? pendingReservations.filter((r) => conflictsById.has(r.id))
				: pendingReservations,
		[onlyConflicts, pendingReservations, conflictsById],
	);
	const visiblePending = filteredPending.slice(0, visibleCount);

	// Summary strip: the soonest request (the list only holds upcoming ones)
	const nextStart = useMemo(() => {
		const first = pendingReservations
			.map((r) => r.occurrences?.[0]?.start_time)
			.filter((s): s is string => Boolean(s))
			.map((s) => new Date(s).getTime());
		return first.length > 0 ? new Date(Math.min(...first)) : null;
	}, [pendingReservations]);

	// Only visible rows that can actually be decided here are selectable
	const selectableIds = useMemo(
		() =>
			visiblePending
				.filter((r) => isDecidableHere(r) && canDecide(r))
				.map((r) => r.id),
		[visiblePending, canDecide],
	);
	// Drop selections for rows that disappeared (decided, filtered away)
	const activeSelected = useMemo(
		() => selectableIds.filter((id) => selectedIds.has(id)),
		[selectableIds, selectedIds],
	);
	const allSelected =
		selectableIds.length > 0 && activeSelected.length === selectableIds.length;

	const toggleSelected = (id: string) =>
		setSelectedIds((prev) => {
			const next = new Set(prev);
			if (next.has(id)) next.delete(id);
			else next.add(id);
			return next;
		});

	const toggleAll = () =>
		setSelectedIds(allSelected ? new Set() : new Set(selectableIds));

	const updateSearch = (next: AdminDashboardSearch) => {
		navigate({
			search: (prev) => ({ ...prev, ...next }),
			replace: true,
		});
	};

	const handleStatusChange = async (id: string, status: ReservationStatus) => {
		await updateReservation.mutateAsync({
			id,
			payload: { status },
		});
	};

	const handleMarkPrinted = async (id: string) => {
		await updateReservation.mutateAsync({
			id,
			payload: { mark_printed: true },
		});
	};

	/** Runs the single-reservation mutation for each id (default: the selected ones) in sequence */
	const runBulk = async (
		action: (id: string) => Promise<unknown>,
		ids: string[] = [...activeSelected],
	) => {
		setBulkBusy(true);
		setBulkError(null);
		const failed: string[] = [];
		for (const id of ids) {
			try {
				await action(id);
			} catch {
				failed.push(id);
			}
		}
		setBulkBusy(false);
		// Keep the failed ones selected so the admin can retry
		setSelectedIds(new Set(failed));
		if (failed.length > 0) {
			setBulkError(
				t(
					"massatoimintoEpaonnistui",
					"{{failed}} / {{total}} varauksen käsittely epäonnistui.",
					{ failed: failed.length, total: ids.length },
				),
			);
		}
	};

	const handleBulkApprove = () =>
		runBulk((id) =>
			updateReservation.mutateAsync({
				id,
				payload: { status: "confirmed" as ReservationStatus },
			}),
		);

	const handleBulkReject = (reason: string) =>
		runBulk((id) => cancelReservation.mutateAsync({ id, reason }));

	const handleRejectEnded = (reason: string) =>
		runBulk(
			(id) => cancelReservation.mutateAsync({ id, reason }),
			endedPending.filter(canDecide).map((r) => r.id),
		);

	const tableProps = {
		resourceMap,
		onStatusChange: handleStatusChange,
		onMarkPrinted: handleMarkPrinted,
		isUpdating: updateReservation.isPending || bulkBusy,
		conflictSource,
		onConflictSourceChange: setConflictSource,
		canDecide,
	};

	return (
		<PageContainer>
			<PageHeader
				title={t("hyvaksynnat", "Hyväksynnät")}
				subtitle={t(
					"hyvaksynnatJonoKuvaus",
					"Kaikki tulevat varauspyynnöt. Päällekkäiset pyynnöt on merkitty.",
				)}
				actions={
					<>
						{isAdmin && (
							<Button variant="outline" asChild>
								<Link to="/admin/reservations">
									<FileJson size={16} aria-hidden="true" />
									{t("varaustenTuontiJaVienti", "Varausten tuonti ja vienti")}
								</Link>
							</Button>
						)}
						<Button variant="outline" asChild>
							<Link
								to="/admin/schedule"
								search={{ resources: selectedResources }}
							>
								<CalendarRange size={16} aria-hidden="true" />
								{t("aikataulu", "Aikataulu")}
							</Link>
						</Button>
					</>
				}
			/>

			<ResourceFilterField
				value={selectedResources}
				onChange={(resources) => updateSearch({ resources })}
				only={isAdmin ? undefined : moderatedIds}
			/>

			{isLoading ? (
				<div className="flex items-center justify-center gap-2 p-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span>
						{t("ladataanHallintapaneelia", "Ladataan hallintapaneelia...")}
					</span>
				</div>
			) : isError ? (
				<Callout variant="danger">
					{t(
						"virheLadattaessaVaraustietoja",
						"Virhe ladattaessa varaustietoja.",
					)}
				</Callout>
			) : (
				<>
					{pendingReservations.length > 0 && (
						<p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-stone-700 tabular-nums dark:text-stone-300">
							<span className="font-semibold">
								{t("odottaaMaara", "{{count}} odottaa", {
									count: pendingReservations.length,
								})}
							</span>
							<span aria-hidden="true">{"·"}</span>
							{conflictsById.size > 0 ? (
								<StatusChip variant="danger" icon={AlertTriangle}>
									{t("ristiriitaaMaara", "{{count}} ristiriitaa", {
										count: conflictsById.size,
									})}
								</StatusChip>
							) : (
								<span>{t("eiRistiriitojaYhteenveto", "ei ristiriitoja")}</span>
							)}
							{nextStart && (
								<>
									<span aria-hidden="true">{"·"}</span>
									<span>
										{t("seuraavaAika", "seuraava: {{time}}", {
											time: `${formatDayMonth(nextStart)} ${formatTime(nextStart)}`,
										})}
									</span>
								</>
							)}
						</p>
					)}

					{/* L1: the pending approvals. No overflow clipping, so the sticky header works. */}
					<section
						aria-labelledby="pending-heading"
						className="@container rounded-md border-2 border-line-strong bg-surface-raised"
					>
						<div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<h2
								id="pending-heading"
								className="flex items-center gap-2 text-lg font-semibold text-stone-900 dark:text-stone-100"
							>
								<Clock
									size={18}
									aria-hidden="true"
									className="text-amber-700 dark:text-amber-400"
								/>
								{t(
									"odottaaHyvksyntLength",
									"Odottaa hyväksyntää ({{length}})",
									{ length: pendingReservations.length },
								)}
							</h2>
							{pendingReservations.length > 1 && (
								<div className="flex flex-wrap items-center gap-3">
									<ToggleChip
										selected={onlyConflicts}
										onClick={() => setOnlyConflicts((v) => !v)}
										disabled={conflictsById.size === 0 && !onlyConflicts}
									>
										<AlertTriangle size={12} aria-hidden="true" />
										{t("vainRistiriidat", "Vain ristiriidat")}
									</ToggleChip>
									<div className="flex items-center gap-2 text-xs text-stone-600 dark:text-stone-400">
										<span aria-hidden="true">{t("jarjesta", "Järjestä")}</span>
										<Select
											size="sm"
											wrapperClassName="w-auto"
											aria-label={t("jarjesta", "Järjestä")}
											value={pendingSort}
											onChange={(e) =>
												setPendingSort(e.target.value as PendingSort)
											}
										>
											<option value="time">
												{t("jarjestaAika", "Ajankohdan mukaan")}
											</option>
											<option value="created">
												{t("jarjestaLuotu", "Luontiajan mukaan")}
											</option>
										</Select>
									</div>
								</div>
							)}
						</div>

						{bulkError && (
							<div className="px-4 pb-3">
								<Callout variant="danger">{bulkError}</Callout>
							</div>
						)}

						{visiblePending.length > 0 ? (
							<>
								<ReservationTable
									rows={visiblePending}
									{...tableProps}
									conflicts={conflictItems}
									groupByDay={pendingSort === "time"}
									selectable={selectableIds.length > 0}
									selectedIds={selectedIds}
									onToggleSelected={toggleSelected}
									selectAll={
										<input
											type="checkbox"
											checked={allSelected}
											onChange={toggleAll}
											aria-label={t("valitseKaikki", "Valitse kaikki")}
											className="size-4 cursor-pointer accent-stone-900 dark:accent-stone-100"
										/>
									}
								/>
								<div className="flex flex-wrap items-center justify-between gap-3 border-t border-stone-300 px-4 py-3 text-sm dark:border-stone-700">
									<p className="text-stone-600 tabular-nums dark:text-stone-400">
										{t("naytetaanMaara", "Näytetään {{shown}} / {{total}}", {
											shown: visiblePending.length,
											total: filteredPending.length,
										})}
									</p>
									{visiblePending.length < filteredPending.length && (
										<Button
											variant="outline"
											size="sm"
											onClick={() => setVisibleCount((c) => c + PAGE_SIZE)}
										>
											{t("naytaLisaa", "Näytä lisää")}
										</Button>
									)}
								</div>
							</>
						) : (
							<div className="px-4 pb-4">
								{onlyConflicts ? (
									<EmptyState
										title={t("eiRistiriitaisia", "Ei ristiriitaisia varauksia")}
										action={
											<Button
												variant="outline"
												size="sm"
												onClick={() => setOnlyConflicts(false)}
											>
												{t("naytaKaikki", "Näytä kaikki")}
											</Button>
										}
									>
										{t(
											"eiRistiriitaisiaKuvaus",
											"Päällekkäisiä pyyntöjä ei ole.",
										)}
									</EmptyState>
								) : (
									<EmptyState
										icon={Check}
										title={t("eiOdottaviaPyyntoja", "Ei odottavia pyyntöjä")}
									>
										{t(
											"eiOdottaviaPyyntojaKuvaus",
											"Kaikki tulevat varauspyynnöt on käsitelty.",
										)}
									</EmptyState>
								)}
							</div>
						)}

						{activeSelected.length > 0 && (
							<div className="sticky bottom-0 z-30 flex flex-wrap items-center gap-2 rounded-b-sm border-t-2 border-stone-800 bg-stone-100 px-4 py-3 dark:border-stone-300 dark:bg-stone-800">
								<span className="mr-auto text-sm font-medium">
									{t("valittuMaara", "{{count}} valittu", {
										count: activeSelected.length,
									})}
								</span>
								<Button
									variant="ghost"
									size="sm"
									disabled={bulkBusy}
									onClick={() => setSelectedIds(new Set())}
								>
									{t("tyhjennaValinta", "Tyhjennä valinta")}
								</Button>
								<BulkRejectDialog
									count={activeSelected.length}
									onConfirm={handleBulkReject}
									busy={bulkBusy}
									trigger={
										<Button variant="outline" size="sm" disabled={bulkBusy}>
											<X size={14} aria-hidden="true" />
											{t("hylkaaValitut", "Hylkää valitut")}
										</Button>
									}
								/>
								<Button
									size="sm"
									disabled={bulkBusy}
									onClick={handleBulkApprove}
								>
									{bulkBusy ? (
										<Loader2 size={14} className="animate-spin" />
									) : (
										<Check size={14} aria-hidden="true" />
									)}
									{t("hyvaksyValitutMaara", "Hyväksy valitut ({{count}})", {
										count: activeSelected.length,
									})}
								</Button>
							</div>
						)}
					</section>

					{endedPending.length > 0 && (
						<HistorySection
							title={t(
								"mennyttaPyyntoaKasittelematta",
								"{{count}} mennyttä pyyntöä käsittelemättä",
								{ count: endedPending.length },
							)}
						>
							<div className="@container">
								<div className="flex flex-wrap items-center justify-between gap-3 px-4 pb-3">
									<p className="text-sm text-stone-600 dark:text-stone-400">
										{t(
											"mennyttaPyyntoaKuvaus",
											"Näiden pyyntöjen aika on jo mennyt. Hylkää ne, niin varaajat saavat tiedon.",
										)}
									</p>
									<BulkRejectDialog
										count={endedPending.length}
										onConfirm={handleRejectEnded}
										busy={bulkBusy}
										trigger={
											<Button variant="outline" size="sm" disabled={bulkBusy}>
												<X size={14} aria-hidden="true" />
												{t("hylkaaKaikkiMaara", "Hylkää kaikki ({{count}})", {
													count: endedPending.length,
												})}
											</Button>
										}
									/>
								</div>
								<ReservationTable
									rows={endedPending}
									{...tableProps}
									selectable={false}
								/>
							</div>
						</HistorySection>
					)}
				</>
			)}
		</PageContainer>
	);
}
