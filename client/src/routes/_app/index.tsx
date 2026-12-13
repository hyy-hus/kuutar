import { createFileRoute, Link } from "@tanstack/react-router";
import {
	Calendar,
	CalendarX,
	CheckCircle2,
	ChevronRight,
	Clock,
	Loader2,
	LogIn,
	Plus,
} from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { BookingFeedbackCards } from "#/components/BookingFeedbackCard";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { groupResources } from "#/components/calendar/ResourceFilter";
import { EmptyState } from "#/components/EmptyState";
import { Footer } from "#/components/Footer";
import { FreeNowList } from "#/components/FreeNowList";
import { HighlightedNews } from "#/components/HighlightedNews";
import { HowToReserve } from "#/components/HowToReserve";
import { OutlookBadge } from "#/components/OutlookBadge";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { RoundNotice } from "#/components/RoundNotice";
import { StatusChip } from "#/components/StatusChip";
import { SurveyPromptCard } from "#/components/SurveyCard";
import { useAuth, useModeration } from "#/hooks/useAuth";
import { useCollections } from "#/hooks/useCollections";
import { useMarkNewsRead, useNewsHighlights } from "#/hooks/useNews";
import { useMyReservations, usePendingQueue } from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { useResourceAvailability } from "#/hooks/useResourceAvailability";
import { useOpenRounds } from "#/hooks/useRounds";
import { addDays, useDateFormatter } from "#/utils/date";
import { stripOutlookPrefix } from "#/utils/reservationTitle";
import { upcomingReservations } from "#/utils/upcomingReservations";

export const Route = createFileRoute("/_app/")({
	component: HomePage,
});

const UPCOMING_LIMIT = 5;

function HomePage() {
	const { t } = useTranslation();
	const { formatRange } = useDateFormatter();
	const { user } = useAuth();
	const { data: resources, isLoading: loadingResources } = useResources();
	const { data: highlights = [] } = useNewsHighlights();
	const markNewsRead = useMarkNewsRead();
	// Rounds the user's group can take part in; a booking there is an application
	const { data: openRounds = [] } = useOpenRounds({ enabled: Boolean(user) });

	// Starts at today's midnight to keep the query key stable through the day;
	// upcomingReservations does the exact cutoff. The API allows a span of 365 days at most.
	const upcomingRange = useMemo(() => {
		const today = addDays(new Date(), 0);
		return { start: today, end: addDays(today, 364) };
	}, []);

	const { data: myReservations, isLoading: loadingMyReservations } =
		useMyReservations(
			{
				startDate: upcomingRange.start.toISOString(),
				endDate: upcomingRange.end.toISOString(),
			},
			{ enabled: Boolean(user) },
		);

	const userUpcoming = useMemo(
		() => upcomingReservations(myReservations ?? [], new Date()),
		[myReservations],
	);

	// The approval queue: every upcoming request. Round applications are handled on their
	// round page, so they are left out here too to keep the count equal to the queue's
	const { isStaff, canDecide } = useModeration();
	const { data: pendingQueue } = usePendingQueue({ enabled: isStaff });
	const pendingCount = useMemo(
		// Only what this user can decide: a moderator's queue also lists mixed requests
		() => pendingQueue?.filter((r) => !r.round_id && canDecide(r)).length ?? 0,
		[pendingQueue, canDecide],
	);

	const resourceNames = useMemo(
		() => new Map(resources?.map((r) => [r.id, r.name]) ?? []),
		[resources],
	);

	// What is free right now, in the order of the resource filter
	const {
		availability,
		now,
		isLoading: loadingAvailability,
	} = useResourceAvailability();
	const { data: collections } = useCollections();
	const orderedResources = useMemo(
		() =>
			groupResources(resources ?? [], collections ?? []).flatMap(
				(group) => group.resources,
			),
		[resources, collections],
	);

	const upcomingSection = (
		<section className="space-y-3">
			<div className="flex items-center justify-between gap-2">
				<h2 className="text-lg font-semibold">
					{t("tulevatVarauksesi", "Tulevat varauksesi")}
				</h2>
				{user && (
					<Button variant="ghost" size="sm" asChild>
						<Link to="/reservations">
							<span>{t("kaikkiVaraukset", "Kaikki varaukset")}</span>
							<ChevronRight size={14} />
						</Link>
					</Button>
				)}
			</div>

			{!user ? (
				<EmptyState
					icon={LogIn}
					title={t(
						"kirjauduSisnNhdksesiOmatTulevatVarauksesiJaTehdksesiUusiaVarauksia",
						"Kirjaudu sisään nähdäksesi omat tulevat varauksesi ja tehdäksesi uusia varauksia.",
					)}
				/>
			) : loadingMyReservations ? (
				<div className="flex items-center justify-center gap-2 p-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span className="text-sm">
						{t("ladataanVarauksia", "Ladataan varauksia...")}
					</span>
				</div>
			) : userUpcoming.length > 0 ? (
				<ul className="space-y-2">
					{userUpcoming
						.slice(0, UPCOMING_LIMIT)
						.map(({ reservation: res, nextOccurrence }) => {
							const isOutlook = res.source === "outlook";
							const resourceName = resourceNames.get(
								nextOccurrence.resource_id,
							);
							return (
								<li key={res.id}>
									<Link
										to="/reservations/$id"
										params={{ id: res.id }}
										className="focus-ring flex flex-col gap-2 rounded-md hover-card border border-line-subtle bg-surface-raised p-3 sm:flex-row sm:items-center sm:justify-between"
									>
										<div className="min-w-0 space-y-0.5">
											<div className="flex min-w-0 items-center gap-2">
												<span className="truncate text-sm font-bold text-stone-900 dark:text-stone-100">
													{isOutlook
														? stripOutlookPrefix(res.title)
														: res.title}
												</span>
												{isOutlook && <OutlookBadge />}
											</div>
											<p className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
												{resourceName && <span>{resourceName} · </span>}
												{formatRange(
													nextOccurrence.start_time,
													nextOccurrence.end_time,
												)}
											</p>
										</div>
										{res.status === "pending" && (
											<StatusChip variant="warning" icon={Clock}>
												{t("odottaa", "Odottaa")}
											</StatusChip>
										)}
										{res.status === "confirmed" && (
											<StatusChip variant="success" icon={CheckCircle2}>
												{t("vahvistettu", "Vahvistettu")}
											</StatusChip>
										)}
									</Link>
								</li>
							);
						})}
				</ul>
			) : (
				<EmptyState
					icon={CalendarX}
					title={t(
						"sinullaEiOleAktiivisiaVarauksiaLhitulevaisuudessa",
						"Sinulla ei ole aktiivisia varauksia lähitulevaisuudessa.",
					)}
				/>
			)}
		</section>
	);

	const freeNowSection = (
		<section className="space-y-3">
			<div className="flex items-center justify-between gap-2">
				<h2 className="text-lg font-semibold">
					{t("vapaanaNyt", "Vapaana nyt")}
				</h2>
				<Button variant="ghost" size="sm" asChild>
					<Link to="/resources">
						<span>{t("selaaKaikkia", "Selaa kaikkia")}</span>
						<ChevronRight size={14} />
					</Link>
				</Button>
			</div>

			{loadingResources || loadingAvailability ? (
				<div className="flex items-center justify-center p-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
				</div>
			) : (
				<FreeNowList
					resources={orderedResources}
					availability={availability}
					now={now}
				/>
			)}
		</section>
	);

	// The footer bleeds out of the shell's padding to the edges of the content area
	return (
		<div className="-mx-4 -my-6 flex min-h-[calc(100%+3rem)] flex-col md:-mx-8">
			<div className="flex-1 px-4 py-6 md:px-8">
				{user ? (
					<PageContainer>
						<PageHeader
							title={t("etusivu", "Etusivu")}
							actions={
								<Button asChild>
									<Link to="/reservations/create">
										<Plus size={18} />
										<span>{t("uusiVaraus", "Uusi varaus")}</span>
									</Link>
								</Button>
							}
						/>

						{isStaff && pendingCount > 0 && (
							<Callout
								variant="warning"
								title={t(
									"odottaviaHyvksyntjLength",
									"Odottavia hyväksyntöjä ({{length}})",
									{ length: pendingCount },
								)}
								action={
									<Button asChild variant="outline" size="sm">
										<Link to="/admin/dashboard">
											<span>{t("ksittelePyynnt", "Käsittele pyynnöt")}</span>
											<ChevronRight size={16} />
										</Link>
									</Button>
								}
							>
								{t(
									"jrjestelmssOnUusiaVarauspyyntjJotkaOdottavatYllpidonVahvistusta",
									"Uudet varaukset odottavat hyväksyntääsi.",
								)}
							</Callout>
						)}

						{openRounds.map((round) => (
							<RoundNotice key={round.id} round={round} />
						))}

						<BookingFeedbackCards />

						<SurveyPromptCard />

						<HighlightedNews
							items={highlights}
							onDismiss={(id) => markNewsRead.mutate(id)}
						/>

						<HowToReserve dismissible />

						<div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
							<div className="lg:col-span-2">{upcomingSection}</div>
							{freeNowSection}
						</div>
					</PageContainer>
				) : (
					<PageContainer>
						<section className="space-y-4 rounded-md border border-stone-300 bg-stone-100 p-6 md:p-8 dark:border-stone-700 dark:bg-stone-900">
							<h1 className="max-w-3xl text-4xl font-extrabold tracking-tight text-stone-900 dark:text-stone-100">
								{t(
									"tervetuloaVaraamaanTilojaJaResursseja",
									"Tervetuloa varaamaan tiloja ja resursseja",
								)}
							</h1>
							<p className="max-w-2xl text-sm text-stone-600 dark:text-stone-400">
								{t(
									"tarkasteleReaaliaikaistaKalenterivaraustilannettaTeeUusiaVarauksiaJaHallinnoiOmiaVarauksiasiHelposti",
									"Katso vapaat ajat kalenterista. Kirjaudu sisään, kun haluat varata.",
								)}
							</p>
							<Button asChild size="lg">
								<Link to="/calendar">
									<Calendar size={18} />
									<span>{t("avaaKalenteri", "Avaa kalenteri")}</span>
								</Link>
							</Button>
						</section>

						<HighlightedNews items={highlights} />

						<HowToReserve />

						<div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
							<div className="lg:col-span-2">{upcomingSection}</div>
							{freeNowSection}
						</div>
					</PageContainer>
				)}
			</div>

			<Footer />
		</div>
	);
}
