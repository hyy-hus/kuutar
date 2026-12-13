import { useQueryClient } from "@tanstack/react-query";
import { createFileRoute, Link } from "@tanstack/react-router";
import { CalendarCheck, History, Loader2, Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { EmptyState } from "#/components/EmptyState";
import { FilterBar } from "#/components/FilterBar";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { PastBookingRow } from "#/components/PastBookingRow";
import { ReservationCard } from "#/components/ReservationCard";
import { ResourceFilterField } from "#/components/ResourceFilterField";
import { RoundNotice } from "#/components/RoundNotice";
import { SegmentedControl } from "#/components/SegmentedControl";
import {
	feedbackKeys,
	useAnswerFeedbackRequest,
	useFeedbackRequest,
	useFeedbackRequests,
} from "#/hooks/useFeedback";
import {
	type PastBooking,
	type ReservationWithOccurrences,
	useMyReservations,
	usePastBookings,
} from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { useOpenRounds } from "#/hooks/useRounds";
import { requireAuthGuard } from "#/utils/authGuard";
import { parseResourceList, touchesResources } from "#/utils/resourceSearch";

type Tab = "upcoming" | "past";

export interface UserDashboardSearch {
	/** Upcoming (default) or past bookings */
	tab?: Tab;
	/** Selected resource ids; missing means all */
	resources?: string[];
}

export const Route = createFileRoute("/_app/reservations/")({
	validateSearch: (search: Record<string, unknown>): UserDashboardSearch => ({
		tab: search.tab === "past" ? "past" : undefined,
		resources: parseResourceList(search.resources, search.resource_id),
	}),
	beforeLoad: async ({ context }) => {
		await requireAuthGuard(context);
	},
	component: UserDashboardPage,
});

/** How far ahead "Tulevat" looks; the API lists at most a year at a time */
const UPCOMING_DAYS = 365;
const PAST_PAGE_SIZE = 20;

function ReservationSection({
	title,
	reservations,
	resourceNames,
}: {
	title: string;
	reservations: ReservationWithOccurrences[];
	resourceNames: Map<string, string>;
}) {
	return (
		<section className="space-y-3">
			<h2 className="text-lg font-semibold text-stone-900 dark:text-stone-100">
				{title}
				<span className="ml-2 text-sm font-normal text-stone-600 tabular-nums dark:text-stone-400">
					{reservations.length}
				</span>
			</h2>
			<ul className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
				{reservations.map((reservation) => (
					<li
						key={reservation.id}
						className="flex min-w-0 flex-col [&>a]:flex-1"
					>
						<ReservationCard
							reservation={reservation}
							resourceNames={resourceNames}
						/>
					</li>
				))}
			</ul>
		</section>
	);
}

function NewReservationButton({ size }: { size?: "sm" }) {
	const { t } = useTranslation();
	return (
		<Button asChild size={size}>
			<Link to="/reservations/create">
				{!size && <Plus size={16} aria-hidden="true" />}
				{t("uusiVaraus", "Uusi varaus")}
			</Link>
		</Button>
	);
}

function UpcomingReservations({
	selectedResources,
	resourceNames,
}: {
	selectedResources: string[] | undefined;
	resourceNames: Map<string, string>;
}) {
	const { t } = useTranslation();
	// Fixed for the visit, so the query key stays the same
	const [range] = useState(() => {
		const start = new Date();
		const end = new Date(start.getTime() + UPCOMING_DAYS * 86_400_000);
		return { startDate: start.toISOString(), endDate: end.toISOString() };
	});
	const { data: reservations, isLoading, isError } = useMyReservations(range);

	const byStatus = (status: ReservationWithOccurrences["status"]) =>
		(reservations ?? []).filter(
			(r) =>
				r.status === status &&
				touchesResources(r.occurrences, selectedResources),
		);
	const pending = byStatus("pending");
	const confirmed = byStatus("confirmed");
	const cancelled = byStatus("cancelled");

	if (isLoading) {
		return (
			<div className="flex items-center justify-center gap-2 p-8 text-sm text-stone-600 dark:text-stone-400">
				<Loader2 className="animate-spin" size={18} aria-hidden="true" />
				<span>{t("ladataanVarauksiasi", "Ladataan varauksiasi...")}</span>
			</div>
		);
	}
	if (isError) {
		return (
			<Callout variant="danger">
				{t("virheLadattaessaVaraustietoja", "Virhe ladattaessa varaustietoja.")}
			</Callout>
		);
	}
	if (pending.length + confirmed.length + cancelled.length === 0) {
		return (
			<EmptyState
				icon={CalendarCheck}
				title={t("eiTuleviaVarauksia", "Ei tulevia varauksia")}
				action={<NewReservationButton size="sm" />}
			/>
		);
	}
	return (
		<>
			{pending.length > 0 && (
				<ReservationSection
					title={t("odottaaHyvaksyntaa", "Odottaa hyväksyntää")}
					reservations={pending}
					resourceNames={resourceNames}
				/>
			)}
			{confirmed.length > 0 && (
				<ReservationSection
					title={t("vahvistetutVarauksetOsio", "Vahvistetut varaukset")}
					reservations={confirmed}
					resourceNames={resourceNames}
				/>
			)}
			{cancelled.length > 0 && (
				<details className="group space-y-3">
					<summary className="focus-ring w-fit cursor-pointer select-none text-lg font-semibold text-stone-900 hover:underline dark:text-stone-100">
						{t("perututVaraukset", "Perutut varaukset")}
						<span className="ml-2 text-sm font-normal text-stone-600 tabular-nums dark:text-stone-400">
							{cancelled.length}
						</span>
					</summary>
					<ul className="mt-3 grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
						{cancelled.map((reservation) => (
							<li
								key={reservation.id}
								className="flex min-w-0 flex-col [&>a]:flex-1"
							>
								<ReservationCard
									reservation={reservation}
									resourceNames={resourceNames}
								/>
							</li>
						))}
					</ul>
				</details>
			)}
		</>
	);
}

/** A past booking with its feedback request loaded and answered on demand */
function PastBookingItem({ booking }: { booking: PastBooking }) {
	const queryClient = useQueryClient();
	const [expanded, setExpanded] = useState(false);
	const { data: request } = useFeedbackRequest(
		expanded ? booking.feedback?.id : undefined,
	);
	const answer = useAnswerFeedbackRequest();
	return (
		<PastBookingRow
			booking={booking}
			expanded={expanded}
			onToggle={() => setExpanded((open) => !open)}
			request={request}
			onSubmit={async (a) => {
				if (!booking.feedback) return;
				await answer.mutateAsync({ id: booking.feedback.id, answer: a });
				queryClient.invalidateQueries({
					queryKey: ["reservations", "my-past"],
				});
				queryClient.invalidateQueries({
					queryKey: feedbackKeys.pendingRequests(),
				});
			}}
		/>
	);
}

function PastBookings({
	selectedResources,
}: {
	selectedResources: string[] | undefined;
}) {
	const { t } = useTranslation();
	const [limit, setLimit] = useState(PAST_PAGE_SIZE);
	const { data, isLoading, isError, isFetching } = usePastBookings(limit);
	const items = (data?.items ?? []).filter(
		(b) =>
			!selectedResources ||
			b.resources.some((r) => selectedResources.includes(r.id)),
	);

	if (isLoading) {
		return <Loader2 className="animate-spin text-stone-500" size={18} />;
	}
	if (isError || !data) {
		return (
			<Callout variant="danger">
				{t("virheLadattaessaVaraustietoja", "Virhe ladattaessa varaustietoja.")}
			</Callout>
		);
	}
	return (
		<section className="space-y-3">
			{items.length === 0 ? (
				<EmptyState
					icon={History}
					title={t("eiMenneitaVarauksia", "Ei menneitä varauksia")}
				/>
			) : (
				<ul className="divide-y divide-stone-200 overflow-hidden rounded-md border-2 border-stone-800 bg-stone-50 dark:divide-stone-800 dark:border-stone-300 dark:bg-stone-900">
					{items.map((booking) => (
						<PastBookingItem
							key={`${booking.reservation_id}-${booking.start_time}`}
							booking={booking}
						/>
					))}
				</ul>
			)}
			{data.items.length < data.total && (
				<div className="flex justify-center">
					<Button
						variant="outline"
						disabled={isFetching}
						onClick={() => setLimit((l) => l + PAST_PAGE_SIZE)}
					>
						{isFetching && <Loader2 className="animate-spin" size={16} />}
						{t("naytaLisaa", "Näytä lisää")}
					</Button>
				</div>
			)}
		</section>
	);
}

function UserDashboardPage() {
	const { t } = useTranslation();
	const search = Route.useSearch();
	const navigate = Route.useNavigate();
	const tab: Tab = search.tab ?? "upcoming";
	const selectedResources = search.resources;

	const { data: resources } = useResources();
	const { data: openRounds } = useOpenRounds();
	const { data: openRequests = [] } = useFeedbackRequests({ enabled: true });

	const resourceNames = useMemo(
		() => new Map(resources?.map((res) => [res.id, res.name])),
		[resources],
	);

	const updateSearch = (next: UserDashboardSearch) => {
		navigate({
			search: (prev) => ({ ...prev, ...next }),
			replace: true,
		});
	};

	return (
		<PageContainer>
			<PageHeader
				title={t("omatVaraukset", "Omat varaukset")}
				actions={<NewReservationButton />}
			/>

			{openRounds && openRounds.length > 0 && (
				<div className="space-y-2">
					{openRounds.map((round) => (
						<RoundNotice key={round.id} round={round} />
					))}
				</div>
			)}

			<FilterBar>
				<SegmentedControl<Tab>
					role="tablist"
					aria-label={t("omatVaraukset", "Omat varaukset")}
					value={tab}
					onChange={(value) =>
						updateSearch({ tab: value === "past" ? "past" : undefined })
					}
					options={[
						{ value: "upcoming", label: t("tulevat", "Tulevat") },
						{
							value: "past",
							// The dot marks bookings waiting for feedback; the count is for screen readers
							label: (
								<>
									{t("menneet", "Menneet")}
									{openRequests.length > 0 && (
										<span className="sr-only">
											{" "}
											{t(
												"odottaaPalautettaCount",
												"({{count}} odottaa palautetta)",
												{ count: openRequests.length },
											)}
										</span>
									)}
								</>
							),
							dot: openRequests.length > 0,
						},
					]}
				/>
				<ResourceFilterField
					className="ml-auto"
					value={selectedResources}
					onChange={(resources) => updateSearch({ resources })}
				/>
			</FilterBar>

			{tab === "past" ? (
				<PastBookings selectedResources={selectedResources} />
			) : (
				<UpcomingReservations
					selectedResources={selectedResources}
					resourceNames={resourceNames}
				/>
			)}
		</PageContainer>
	);
}
