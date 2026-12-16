import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import {
	CalendarPlus,
	Check,
	Mail,
	Pencil,
	Phone,
	RotateCcw,
	Trash2,
	X,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { openAuthDialog } from "#/components/AccountArea";
import { BackLink } from "#/components/BackLink";
import { BookingFeedbackAnswer } from "#/components/BookingFeedbackAnswer";
import { BookingFeedbackCard } from "#/components/BookingFeedbackCard";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { CancelReservationDialog } from "#/components/CancelReservationDialog";
import { DetailLayout } from "#/components/DetailLayout";
import { OccurrenceActions } from "#/components/OccurrenceActions";
import { OccurrenceList } from "#/components/OccurrenceList";
import { OutlookBadge } from "#/components/OutlookBadge";
import { PageContainer } from "#/components/PageContainer";
import { ReservationStatusChip } from "#/components/ReservationStatusChip";
import { RichTextContent } from "#/components/RichTextContent";
import { useAuth, useIsAdmin, useModeration } from "#/hooks/useAuth";
import { useDownloadReservationIcs } from "#/hooks/useCalendarFeed";
import {
	useAnswerFeedbackRequest,
	useBookingFeedback,
	useFeedbackRequest,
} from "#/hooks/useFeedback";
import {
	useDeleteReservation,
	useReservation,
	useSplitReservation,
	useUpdateReservation,
} from "#/hooks/useReservations";
import { useResources } from "#/hooks/useResorces";
import { useDateFormatter } from "#/utils/date";
import { canSplitOccurrence, planSplit } from "#/utils/series";

interface ReservationSearch {
	/** A feedback request to answer, from the request email */
	feedback?: string;
}

export const Route = createFileRoute("/_app/reservations/$id")({
	validateSearch: (search: Record<string, unknown>): ReservationSearch => ({
		feedback:
			typeof search.feedback === "string" && search.feedback
				? search.feedback
				: undefined,
	}),
	component: ViewReservationPage,
});

/** The feedback form the request email links to; asks guests to sign in first */
function FeedbackFromLink({ requestId }: { requestId: string }) {
	const { t } = useTranslation();
	const { user } = useAuth();
	const { data: request, isError } = useFeedbackRequest(
		user ? requestId : undefined,
	);
	const answer = useAnswerFeedbackRequest();
	// Stays up after answering so the thanks can be read
	const [answered, setAnswered] = useState(false);

	if (!user) {
		return (
			<Callout
				variant="info"
				title={t(
					"kirjauduAntaaksesiPalautetta",
					"Kirjaudu antaaksesi palautetta",
				)}
			>
				<Button size="sm" className="mt-2" onClick={openAuthDialog}>
					{t("kirjauduSisaan", "Kirjaudu sisään")}
				</Button>
			</Callout>
		);
	}
	if (isError) {
		return (
			<Callout variant="warning">
				{t(
					"palautepyyntoaEiLoytynyt",
					"Palautepyyntöä ei löytynyt. Se voi kuulua toiselle käyttäjälle.",
				)}
			</Callout>
		);
	}
	if (!request) return null;
	if (request.answered && !answered) {
		return (
			<Callout variant="success">
				{t(
					"palauteJoAnnettu",
					"Olet jo antanut palautetta tästä varauksesta. Kiitos!",
				)}
			</Callout>
		);
	}
	return (
		<BookingFeedbackCard
			request={request}
			onSubmit={async (a) => {
				await answer.mutateAsync({ id: request.id, answer: a });
				setAnswered(true);
			}}
		/>
	);
}

/** What the booker said about this reservation's bookings, for staff */
function FeedbackForStaff({ reservationId }: { reservationId: string }) {
	const { t } = useTranslation();
	const { data } = useBookingFeedback({
		status: "all",
		reservationId,
		limit: 20,
	});
	if (!data || data.items.length === 0) return null;
	return (
		<section className="space-y-3">
			<h2 className="text-lg font-semibold text-stone-900 dark:text-stone-100">
				{t("varaajanPalaute", "Varaajan palaute ({{count}})", {
					count: data.total,
				})}
			</h2>
			<ul className="space-y-4">
				{data.items.map((item) => (
					<li
						key={item.id}
						className="rounded-md border border-stone-300 p-3 dark:border-stone-700"
					>
						<BookingFeedbackAnswer item={item} showTitle={false} />
					</li>
				))}
			</ul>
		</section>
	);
}

function Section({ title, children }: { title: string; children: ReactNode }) {
	return (
		<section className="space-y-3">
			<h2 className="text-lg font-semibold text-stone-900 dark:text-stone-100">
				{title}
			</h2>
			{children}
		</section>
	);
}

function ViewReservationPage() {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const { id } = Route.useParams();
	const { feedback: feedbackRequestId } = Route.useSearch();
	const navigate = useNavigate();
	const { isAdmin } = useIsAdmin();
	const { canDecide: mayDecide, moderatedIds } = useModeration();
	const { user } = useAuth();

	const { data: reservation, isLoading, isError } = useReservation(id);
	const { data: resources } = useResources();
	const deleteReservation = useDeleteReservation();
	const splitReservation = useSplitReservation();
	const downloadIcs = useDownloadReservationIcs();
	const updateReservation = useUpdateReservation();

	if (isLoading) {
		return (
			<PageContainer>
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t("ladataanVarausta", "Ladataan varausta...")}
				</p>
			</PageContainer>
		);
	}

	if (isError || !reservation || !reservation.title) {
		return (
			<PageContainer width="default">
				<BackLink to="/reservations">
					{t("takaisinOmiinVarauksiin", "Takaisin omiin varauksiin")}
				</BackLink>
				{feedbackRequestId ? (
					<FeedbackFromLink requestId={feedbackRequestId} />
				) : (
					<Callout variant="danger">
						{t("varaustaEiLytynyt", "Varausta ei löytynyt.")}
					</Callout>
				)}
			</PageContainer>
		);
	}

	const isOutlook = reservation.source === "outlook";
	// Round applications are decided by the round's allocation, never approved one by one
	const isRoundApplication = !!reservation.round_id;
	// Admins, and moderators of every resource in it, decide and annotate it
	const decides = mayDecide(reservation) && !isOutlook && !isRoundApplication;
	const staffView = isAdmin || decides;
	// Contact details are only returned by the server to staff and the owner
	const canSeeContact =
		staffView || (!!user && user.id === reservation.user_id);
	// Outlook is the source of truth for imported reservations
	const canEdit =
		!isOutlook && (isAdmin || (!!user && user.id === reservation.user_id));
	const isCancelled = reservation.status === "cancelled";
	const isPending = reservation.status === "pending";
	const canDecide = decides && isPending;
	const canCancel = (canEdit || decides) && !isCancelled;
	const occurrences = reservation.occurrences || [];
	const resourceNames = new Map(resources?.map((r) => [r.id, r.name]));
	// Admins, and moderators of any of its resources, see what the booker said about it
	const seesFeedback =
		isAdmin || occurrences.some((o) => moderatedIds.has(o.resource_id));

	const rrule = reservation.rrule;
	// One time of a series is edited or cancelled on its own, the rest stays as it is
	const canChangeOneTime = canEdit && !isCancelled;
	const handleCancelOccurrence = async (
		occurrence: (typeof occurrences)[number],
		reason: string,
	) => {
		if (!rrule) return;
		await splitReservation.mutateAsync({
			id: reservation.id,
			...planSplit(rrule, occurrences, occurrence),
			cancel: { reason: reason || null },
		});
	};

	const handleDelete = async () => {
		if (
			confirm(
				t(
					"vahvistaVarauksenPoisto",
					"Haluatko varmasti poistaa tämän varauksen pysyvästi? Jos varaus vain peruuntuu, käytä Peru varaus -toimintoa.",
				),
			)
		) {
			await deleteReservation.mutateAsync(id);
			navigate({ to: "/calendar" });
		}
	};

	const hasContact =
		reservation.contact_person ||
		reservation.contact_email ||
		reservation.contact_phone ||
		(staffView && reservation.admin_notes);

	const actions = (
		<>
			{canDecide && (
				<Button
					disabled={updateReservation.isPending}
					onClick={() =>
						updateReservation.mutate({
							id,
							payload: { status: "confirmed" },
						})
					}
				>
					<Check size={16} aria-hidden="true" />
					{t("hyvksy", "Hyväksy")}
				</Button>
			)}
			{canEdit && (
				<Button variant="outline" asChild>
					<Link to="/reservations/edit/$id" params={{ id }}>
						<Pencil size={16} aria-hidden="true" />
						{t("muokkaa", "Muokkaa")}
					</Link>
				</Button>
			)}
			{canCancel && (
				<CancelReservationDialog
					reservationId={id}
					reservationTitle={reservation.title}
					trigger={
						<Button variant="outline">
							<X size={16} aria-hidden="true" />
							{canDecide ? t("hylk", "Hylkää") : t("peruVaraus", "Peru varaus")}
						</Button>
					}
				/>
			)}
			{(isAdmin || decides) && isCancelled && !isOutlook && (
				<Button
					variant="outline"
					disabled={updateReservation.isPending}
					onClick={() =>
						updateReservation.mutate({ id, payload: { status: "pending" } })
					}
				>
					<RotateCcw size={16} aria-hidden="true" />
					{t("palautaOdottavaksi", "Palauta odottavaksi")}
				</Button>
			)}
			{!isCancelled && (
				<Button
					variant="outline"
					disabled={downloadIcs.isPending}
					onClick={() => downloadIcs.mutate(id)}
				>
					<CalendarPlus size={16} aria-hidden="true" />
					{t("lisaaKalenteriin", "Lisää kalenteriin")}
				</Button>
			)}
		</>
	);

	return (
		<DetailLayout
			title={reservation.title}
			status={
				<>
					<ReservationStatusChip status={reservation.status} />
					{isOutlook && <OutlookBadge />}
				</>
			}
			subtitle={
				reservation.user_name
					? `${t("varaaja", "Varaaja")}: ${reservation.user_name}${
							staffView && reservation.user_email
								? ` (${reservation.user_email})`
								: ""
						}`
					: undefined
			}
			back={
				<BackLink to="/reservations">
					{t("takaisinOmiinVarauksiin", "Takaisin omiin varauksiin")}
				</BackLink>
			}
			actions={actions}
			dangerZone={
				!isOutlook && isAdmin ? (
					<Button
						variant="danger-outline"
						onClick={handleDelete}
						disabled={deleteReservation.isPending}
					>
						<Trash2 size={16} aria-hidden="true" />
						{t("poista", "Poista")}
					</Button>
				) : undefined
			}
			technical={{
				id: reservation.id,
				createdAt: reservation.created_at,
				updatedAt: reservation.updated_at,
			}}
		>
			{downloadIcs.error && (
				<Callout variant="danger">{downloadIcs.error.message}</Callout>
			)}
			{isCancelled && (
				<Callout
					variant="danger"
					title={
						<>
							{t("varausPeruttu", "Varaus on peruttu")}
							{reservation.cancelled_at && (
								<span className="font-normal tabular-nums">
									{" · "}
									{formatDateTime(reservation.cancelled_at)}
								</span>
							)}
						</>
					}
				>
					{reservation.cancel_reason && (
						<>
							{t("peruutuksenSyy", "Peruutuksen syy")}
							{": "}
							{reservation.cancel_reason}
						</>
					)}
				</Callout>
			)}

			{feedbackRequestId && <FeedbackFromLink requestId={feedbackRequestId} />}

			<RichTextContent
				value={reservation.description}
				className="text-sm text-stone-700 dark:text-stone-300"
			/>

			<Section
				title={t("varatutAjat", "Varatut ajat ja resurssit ({{count}})", {
					count: occurrences.length,
				})}
			>
				<OccurrenceList
					occurrences={occurrences}
					resourceNames={resourceNames}
					renderAction={(occ) =>
						canChangeOneTime && canSplitOccurrence(rrule, occurrences, occ) ? (
							<OccurrenceActions
								reservationId={reservation.id}
								reservationTitle={reservation.title}
								occurrence={occ}
								onCancel={(reason) => handleCancelOccurrence(occ, reason)}
							/>
						) : null
					}
				/>
			</Section>

			{/* Private message from the reserver (admin or owner) */}
			{canSeeContact && reservation.message_to_admins && (
				<Section title={t("viestiYllapidolle", "Viesti ylläpidolle")}>
					<p className="whitespace-pre-line text-sm text-stone-700 dark:text-stone-300">
						{reservation.message_to_admins}
					</p>
				</Section>
			)}

			{canSeeContact && hasContact && (
				<Section title={t("yhteystiedot", "Yhteystiedot")}>
					<dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
						{reservation.contact_person && (
							<>
								<dt className="text-stone-600 dark:text-stone-400">
									{t("yhteyshenkilo", "Yhteyshenkilö")}
								</dt>
								<dd>{reservation.contact_person}</dd>
							</>
						)}
						{reservation.contact_email && (
							<>
								<dt className="text-stone-600 dark:text-stone-400">
									<Mail size={14} className="inline" aria-hidden="true" />{" "}
									{t("yhteysSähköposti", "Sähköposti")}
								</dt>
								<dd>
									<a
										href={`mailto:${reservation.contact_email}`}
										className="text-purple-700 hover:underline dark:text-purple-400"
									>
										{reservation.contact_email}
									</a>
								</dd>
							</>
						)}
						{reservation.contact_phone && (
							<>
								<dt className="text-stone-600 dark:text-stone-400">
									<Phone size={14} className="inline" aria-hidden="true" />{" "}
									{t("puhelinnumero", "Puhelinnumero")}
								</dt>
								<dd>
									<a
										href={`tel:${reservation.contact_phone}`}
										className="text-purple-700 hover:underline dark:text-purple-400"
									>
										{reservation.contact_phone}
									</a>
								</dd>
							</>
						)}
						{staffView && reservation.admin_notes && (
							<>
								<dt className="text-stone-600 dark:text-stone-400">
									{t("muistiinpanot", "Muistiinpanot")}
								</dt>
								<dd className="whitespace-pre-line">
									{reservation.admin_notes}
								</dd>
							</>
						)}
					</dl>
				</Section>
			)}

			{seesFeedback && <FeedbackForStaff reservationId={reservation.id} />}
		</DetailLayout>
	);
}
