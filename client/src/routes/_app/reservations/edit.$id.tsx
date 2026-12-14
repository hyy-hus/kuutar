import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { BackLink } from "#/components/BackLink";
import { Callout } from "#/components/Callout";
import { FormLayout } from "#/components/FormLayout";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import {
	ReservationForm,
	type ReservationFormValues,
} from "#/components/ReservationForm";
import { getDefaultContact, useAuth } from "#/hooks/useAuth";
import {
	useReservation,
	useSplitReservation,
	useUpdateReservation,
} from "#/hooks/useReservations";
import { requireAuthGuard } from "#/utils/authGuard";
import { formatDateTimeLocal } from "#/utils/date";
import {
	compactLocalizedRichText,
	toLocalizedRichText,
} from "#/utils/richText";
import {
	canSplitOccurrence,
	occurrenceEditDefaults,
	planSplit,
	seriesFirstTimes,
} from "#/utils/series";

interface EditReservationSearch {
	/** One time of a series to edit on its own, leaving the rest of the series as it is */
	occurrence?: string;
}

export const Route = createFileRoute("/_app/reservations/edit/$id")({
	validateSearch: (search: Record<string, unknown>): EditReservationSearch => ({
		occurrence:
			typeof search.occurrence === "string" ? search.occurrence : undefined,
	}),
	beforeLoad: async ({ context }) => {
		await requireAuthGuard(context);
	},
	component: EditReservationPage,
});

function EditReservationPage() {
	const { t } = useTranslation();
	const { id } = Route.useParams();
	const { occurrence: occurrenceId } = Route.useSearch();
	const navigate = useNavigate();
	const { data: reservation, isLoading } = useReservation(id);
	const updateReservation = useUpdateReservation();
	const splitReservation = useSplitReservation();
	const { user } = useAuth();

	if (isLoading)
		return (
			<PageContainer width="narrow">
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t("ladataanVarausta", "Ladataan varausta...")}
				</p>
			</PageContainer>
		);
	if (!reservation)
		return (
			<PageContainer width="narrow">
				<Callout variant="danger">
					{t("varaustaEiLytynyt", "Varausta ei löytynyt.")}
				</Callout>
			</PageContainer>
		);

	const occurrences = reservation.occurrences ?? [];
	// Editing one time of a series: only a time that can be split off; otherwise the whole
	// reservation, as without the parameter
	const single =
		occurrenceId && reservation.rrule
			? occurrenceEditDefaults(occurrences, occurrenceId)
			: undefined;
	const singleTime =
		single &&
		canSplitOccurrence(reservation.rrule, occurrences, single.occurrence)
			? single
			: undefined;

	const firstOccurrence = occurrences[0];
	const firstTimes = singleTime
		? { start: singleTime.start, end: singleTime.end }
		: firstOccurrence
			? seriesFirstTimes(reservation.rrule, firstOccurrence)
			: null;

	// Extract all unique resource IDs across occurrences
	const resourceIds =
		singleTime?.resource_ids ??
		Array.from(new Set(occurrences.map((occ) => occ.resource_id)));

	// Fall back to the owner's saved defaults when the reservation has no contact info
	const fallbackContact =
		user && user.id === reservation.user_id
			? getDefaultContact(user)
			: getDefaultContact(null);

	const backToReservation = () =>
		navigate({ to: "/reservations/$id", params: { id: reservation.id } });

	const handleSubmit = async (values: ReservationFormValues) => {
		const changes = {
			title: values.title,
			// An empty document clears the description; omitting it would keep the old one
			description: compactLocalizedRichText(values.description ?? {}) ?? {},
			message_to_admins: values.message_to_admins ?? "",
			status: values.status,
			// An empty string clears the field; null would keep the old value
			admin_notes: values.admin_notes ?? "",
			contact_person: values.contact_person ?? "",
			contact_email: values.contact_email ?? "",
			contact_phone: values.contact_phone ?? "",
			occurrences: values.occurrences ?? [],
		};

		if (singleTime && reservation.rrule) {
			// The time leaves the series and is edited in one step; the series keeps the rest
			const created = await splitReservation.mutateAsync({
				id: reservation.id,
				...planSplit(reservation.rrule, occurrences, singleTime.occurrence),
				changes: { ...changes, rrule: null },
			});
			navigate({ to: "/reservations/$id", params: { id: created.id } });
			return;
		}

		await updateReservation.mutateAsync({
			id: reservation.id,
			payload: { ...changes, rrule: values.rrule || null },
		});
		backToReservation();
	};

	return (
		<FormLayout width="guided">
			<PageHeader
				back={
					<BackLink to="/reservations/$id" params={{ id }}>
						{t("takaisinVaraukseen", "Takaisin varaukseen")}
					</BackLink>
				}
				title={
					singleTime
						? t("muokkaaYhtaAikaa", "Muokkaa yhtä aikaa")
						: t("muokkaaVarausta", "Muokkaa varausta")
				}
			/>
			{singleTime && (
				<Callout variant="info">
					{t(
						"yhdenAjanMuokkausOhje",
						"Muutokset koskevat vain tätä aikaa. Se irrotetaan sarjasta omaksi varauksekseen, ja sarjan muut ajat pysyvät ennallaan.",
					)}
				</Callout>
			)}
			<ReservationForm
				reservationId={reservation.id}
				singleTime={!!singleTime}
				defaultValues={{
					title: reservation.title,
					description: toLocalizedRichText(reservation.description),
					message_to_admins: reservation.message_to_admins ?? "",
					status: reservation.status,
					admin_notes: reservation.admin_notes ?? "",
					contact_person:
						reservation.contact_person || fallbackContact.contact_person,
					contact_email:
						reservation.contact_email || fallbackContact.contact_email,
					contact_phone:
						reservation.contact_phone || fallbackContact.contact_phone,
					rrule: singleTime ? null : reservation.rrule,
					resource_ids: resourceIds,
					start_time: firstTimes ? formatDateTimeLocal(firstTimes.start) : "",
					end_time: firstTimes ? formatDateTimeLocal(firstTimes.end) : "",
					occurrences,
				}}
				onSubmit={handleSubmit}
				onCancel={backToReservation}
				isSubmitting={updateReservation.isPending || splitReservation.isPending}
				submitLabel={t("tallennaMuutokset", "Tallenna muutokset")}
				isCreate={false}
			/>
		</FormLayout>
	);
}
