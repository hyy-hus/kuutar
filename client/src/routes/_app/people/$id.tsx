import { createFileRoute, Link, redirect } from "@tanstack/react-router";
import { CalendarCheck, CalendarDays, Loader2 } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { DetailLayout } from "#/components/DetailLayout";
import { EmptyState } from "#/components/EmptyState";
import { ReservationCard } from "#/components/ReservationCard";
import { usePerson, usePersonReservations } from "#/hooks/usePeople";
import { useResources } from "#/hooks/useResorces";
import { requireAuthGuard } from "#/utils/authGuard";
import { formatYYYYMMDD } from "#/utils/date";

export const Route = createFileRoute("/_app/people/$id")({
	beforeLoad: async ({ context, params }) => {
		const user = await requireAuthGuard(context);
		// Your own bookings, past ones included, are in My bookings
		if (user.id === params.id) throw redirect({ to: "/reservations" });
	},
	component: PersonPage,
});

/** A person's upcoming bookings, as far as the user can see them in the calendar */
function PersonPage() {
	const { t } = useTranslation();
	const { id } = Route.useParams();
	const { data: person, isLoading, isError } = usePerson(id);
	const reservations = usePersonReservations(id);
	const { data: resources } = useResources();
	const resourceNames = useMemo(
		() => new Map(resources?.map((r) => [r.id, r.name])),
		[resources],
	);

	if (isLoading) {
		return <Loader2 className="animate-spin text-stone-500" size={18} />;
	}
	if (isError || !person) {
		return (
			<Callout variant="danger">
				{t(
					"henkiloaEiLoytynytOhje",
					"Henkilöä ei löytynyt. Henkilöt näkyvät haussa, kun heillä on varauksia, jotka voit nähdä kalenterissa.",
				)}
			</Callout>
		);
	}

	const list = reservations.data ?? [];
	// Open the calendar on their next booking rather than on an empty today
	const next = list
		.flatMap((r) => r.occurrences ?? [])
		.map((o) => o.start_time)
		.filter((start) => new Date(start).getTime() > Date.now())
		.sort()[0];
	return (
		<DetailLayout
			width="wide"
			title={person.name}
			subtitle={t("henkilonTulevatVaraukset", "Tulevat varaukset")}
			actions={
				<Button variant="outline" asChild>
					<Link
						to="/calendar"
						search={{
							user: person.id,
							start: next ? formatYYYYMMDD(new Date(next)) : undefined,
						}}
					>
						<CalendarDays size={16} aria-hidden="true" />
						{t("naytaKalenterissa", "Näytä kalenterissa")}
					</Link>
				</Button>
			}
		>
			{reservations.isLoading ? (
				<Loader2 className="animate-spin text-stone-500" size={18} />
			) : reservations.isError ? (
				<Callout variant="danger">
					{t(
						"virheLadattaessaVaraustietoja",
						"Virhe ladattaessa varaustietoja.",
					)}
				</Callout>
			) : list.length === 0 ? (
				<EmptyState
					icon={CalendarCheck}
					title={t("eiTuleviaVarauksia", "Ei tulevia varauksia")}
				/>
			) : (
				<ul className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
					{list.map((reservation) => (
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
			)}
		</DetailLayout>
	);
}
