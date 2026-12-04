import { createFileRoute, Link } from "@tanstack/react-router";
import { CalendarCheck, CalendarRange, Loader2, Printer } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	HistorySection,
	ReservationTable,
	sortByDateAsc,
} from "#/components/AdminReservationTable";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { EmptyState } from "#/components/EmptyState";
import { FilterBar } from "#/components/FilterBar";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { PeriodNavigator } from "#/components/PeriodNavigator";
import { ResourceFilterField } from "#/components/ResourceFilterField";
import { useModeration } from "#/hooks/useAuth";
import {
	type ReservationStatus,
	type ReservationWithOccurrences,
	useReservations,
	useUpdateReservation,
} from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { requireStaffGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";
import { getPeriodRange, getWeekRange } from "#/utils/period";
import { parseResourceList, touchesResources } from "#/utils/resourceSearch";

type SchedulePeriod = "week" | 1;
const LENGTHS = ["week", 1] as const satisfies readonly SchedulePeriod[];

export interface ScheduleSearch {
	start_date?: string;
	/** A Monday-to-Sunday week (default) or a calendar month */
	period?: "week" | "month";
	/** Selected resource ids; missing means all */
	resources?: string[];
}

export const Route = createFileRoute("/_app/admin/schedule")({
	beforeLoad: async ({ context }) => {
		await requireStaffGuard(context);
	},
	validateSearch: (search: Record<string, unknown>): ScheduleSearch => ({
		start_date:
			typeof search.start_date === "string" ? search.start_date : undefined,
		period: search.period === "month" ? "month" : undefined,
		resources: parseResourceList(search.resources, search.resource_id),
	}),
	component: SchedulePage,
});

/**
 * One row per occurrence on the selected resources, so a series shows on each of its days.
 * The listing already holds only the occurrences inside the period.
 */
function byOccurrence(
	reservations: ReservationWithOccurrences[],
	resources: string[] | undefined,
): ReservationWithOccurrences[] {
	return reservations
		.flatMap((r) =>
			(r.occurrences ?? [])
				.filter((o) => !resources || resources.includes(o.resource_id))
				.map((o) => ({ ...r, occurrences: [o] })),
		)
		.sort(sortByDateAsc);
}

/** Reservations to print, each once, in the order they first appear */
const uniqueIds = (rows: ReservationWithOccurrences[]) => [
	...new Set(rows.map((r) => r.id)),
];

/**
 * What happens on the selected resources in a week or a month: confirmed reservations by day,
 * with the contracts to print. Pending and cancelled reservations of the period are below.
 */
function SchedulePage() {
	const { t } = useTranslation();
	const { formatDateOnly } = useDateFormatter();
	const search = Route.useSearch();
	const navigate = Route.useNavigate();

	const [conflictSource, setConflictSource] =
		useState<ReservationWithOccurrences | null>(null);

	const { data: resources } = useResources();
	const { isAdmin, moderatedIds, canDecide } = useModeration();
	const updateReservation = useUpdateReservation();

	const resourceMap = useMemo(
		() => new Map(resources?.map((r) => [r.id, r.name]) ?? []),
		[resources],
	);

	const length: SchedulePeriod = search.period === "month" ? 1 : "week";
	const selectedResources = search.resources;

	const { start, startDateISO, endDateISO } = useMemo(
		() =>
			length === "week"
				? getWeekRange(search.start_date)
				: getPeriodRange(search.start_date, 1),
		[search.start_date, length],
	);
	const end = new Date(endDateISO);

	const {
		data: reservations,
		isLoading,
		isError,
	} = useReservations({
		startDate: startDateISO,
		endDate: endDateISO,
		moderated: true,
	});

	const { confirmed, pending, cancelled } = useMemo(() => {
		const all = (reservations ?? []).filter((r) =>
			touchesResources(r.occurrences, selectedResources),
		);
		const withStatus = (status: ReservationStatus) =>
			byOccurrence(
				all.filter((r) => r.status === status),
				selectedResources,
			);
		return {
			confirmed: withStatus("confirmed"),
			pending: withStatus("pending"),
			cancelled: withStatus("cancelled"),
		};
	}, [reservations, selectedResources]);

	// A row lists one occurrence; whether it can be printed depends on the whole reservation
	const decidableIds = useMemo(
		() =>
			new Set(
				(reservations ?? []).filter((r) => canDecide(r)).map((r) => r.id),
			),
		[reservations, canDecide],
	);
	const printable = useMemo(
		() => confirmed.filter((r) => decidableIds.has(r.id)),
		[confirmed, decidableIds],
	);
	const toPrint = useMemo(() => uniqueIds(printable), [printable]);
	const unprinted = useMemo(
		() => uniqueIds(printable.filter((r) => !r.contract_printed_at)),
		[printable],
	);

	const updateSearch = (next: {
		start_date?: string;
		months?: SchedulePeriod;
		resources?: string[];
	}) => {
		const { months, ...rest } = next;
		navigate({
			search: (prev) => ({
				...prev,
				...rest,
				...(months !== undefined && {
					period: months === 1 ? ("month" as const) : undefined,
				}),
			}),
			replace: true,
		});
	};

	/** Opens the contracts first (a window opened after an await is blocked), then marks them printed */
	const print = async (ids: string[]) => {
		if (ids.length === 0) return;
		window.open(
			`/contracts/batch-print?reservation_ids=${ids.join(",")}`,
			"_blank",
		);
		await Promise.all(
			ids.map((id) =>
				updateReservation.mutateAsync({
					id,
					payload: { mark_printed: true },
				}),
			),
		);
	};

	const tableProps = {
		resourceMap,
		onStatusChange: (id: string, status: ReservationStatus) =>
			updateReservation.mutateAsync({ id, payload: { status } }),
		onMarkPrinted: async (id: string) => {
			await updateReservation.mutateAsync({
				id,
				payload: { mark_printed: true },
			});
		},
		isUpdating: updateReservation.isPending,
		conflictSource,
		onConflictSourceChange: setConflictSource,
		selectable: false,
		groupByDay: true,
		canDecide: (row: ReservationWithOccurrences) => decidableIds.has(row.id),
	};

	return (
		<PageContainer>
			<PageHeader
				title={t("aikataulu", "Aikataulu")}
				subtitle={t(
					"aikatauluKuvaus",
					"Valittujen resurssien varaukset päivittäin. Tulosta sopimukset viikon tai kuukauden varauksille.",
				)}
				actions={
					<>
						<Button
							variant="outline"
							disabled={toPrint.length === 0}
							onClick={() => print(toPrint)}
						>
							<Printer size={16} aria-hidden="true" />
							{t("tulostaKaikkiMaara", "Tulosta kaikki ({{count}})", {
								count: toPrint.length,
							})}
						</Button>
						<Button
							disabled={unprinted.length === 0}
							onClick={() => print(unprinted)}
						>
							<Printer size={16} aria-hidden="true" />
							{t(
								"tulostaTulostamattomatMaara",
								"Tulosta tulostamattomat ({{count}})",
								{ count: unprinted.length },
							)}
						</Button>
					</>
				}
			/>

			<FilterBar>
				<PeriodNavigator
					start={start}
					months={length}
					lengths={LENGTHS}
					onChange={updateSearch}
				/>
			</FilterBar>

			<ResourceFilterField
				value={selectedResources}
				onChange={(resources) => updateSearch({ resources })}
				only={isAdmin ? undefined : moderatedIds}
			/>

			{isLoading ? (
				<div className="flex items-center justify-center gap-2 p-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span>{t("ladataanVarauksia", "Ladataan varauksia...")}</span>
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
					<section
						aria-labelledby="confirmed-heading"
						className="@container rounded-md border-2 border-line-strong bg-surface-raised"
					>
						<div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<h2
								id="confirmed-heading"
								className="flex items-center gap-2 text-lg font-semibold text-stone-900 dark:text-stone-100"
							>
								<CalendarCheck
									size={18}
									aria-hidden="true"
									className="text-emerald-700 dark:text-emerald-400"
								/>
								{t("vahvistetutMaara", "Vahvistetut ({{count}})", {
									count: confirmed.length,
								})}
							</h2>
							{toPrint.length > 0 && (
								<p className="text-sm text-stone-600 tabular-nums dark:text-stone-400">
									{t(
										"tulostamattaMaara",
										"{{count}} / {{total}} sopimusta tulostamatta",
										{ count: unprinted.length, total: toPrint.length },
									)}
								</p>
							)}
						</div>
						{confirmed.length > 0 ? (
							<ReservationTable rows={confirmed} {...tableProps} />
						) : (
							<div className="px-4 pb-4">
								<EmptyState
									icon={CalendarRange}
									title={t(
										"eiVahvistettujaVarauksiaJaksolla",
										"Ei vahvistettuja varauksia {{start}}–{{end}}",
										{ start: formatDateOnly(start), end: formatDateOnly(end) },
									)}
								/>
							</div>
						)}
					</section>

					<div className="space-y-3">
						<HistorySection
							title={t("odottaaHyvaksyntaa", "Odottaa hyväksyntää")}
							count={pending.length}
							emptyText={t(
								"eiOdottaviaJaksolla",
								"Ei odottavia varauksia tällä jaksolla.",
							)}
						>
							<div className="@container">
								<p className="px-4 pb-3 text-sm text-stone-600 dark:text-stone-400">
									<Link
										to="/admin/dashboard"
										search={{ resources: selectedResources }}
										className="focus-ring underline"
									>
										{t("kasitteleHyvaksynnoissa", "Käsittele hyväksynnöissä")}
									</Link>
								</p>
								<ReservationTable rows={pending} {...tableProps} />
							</div>
						</HistorySection>

						<HistorySection
							title={t(
								"hylatytJaPerututOtsikko",
								"Hylätyt ja perutut varaukset",
							)}
							count={cancelled.length}
							emptyText={t(
								"eiHylttyjVarauksiaValitullaAikavlill",
								"Ei hylättyjä varauksia valitulla aikavälillä.",
							)}
						>
							<div className="@container">
								<ReservationTable rows={cancelled} {...tableProps} />
							</div>
						</HistorySection>
					</div>
				</>
			)}
		</PageContainer>
	);
}
