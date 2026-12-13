import { useTranslation } from "react-i18next";
import type { ReservationWithOccurrences } from "#/hooks/useReservations";
import { useDateFormatter } from "#/utils/date";
import { EntityCard } from "./EntityCard";
import { OutlookBadge } from "./OutlookBadge";
import { ReservationStatusChip } from "./ReservationStatusChip";

export interface ReservationCardProps {
	reservation: ReservationWithOccurrences;
	resourceNames: Map<string, string>;
}

/** A reservation in a list: title, first time (+ how many more), resources and status */
export function ReservationCard({
	reservation,
	resourceNames,
}: ReservationCardProps) {
	const { t } = useTranslation();
	const { formatRange } = useDateFormatter();
	const occurrences = reservation.occurrences ?? [];
	const first = occurrences[0];
	const resources = [
		...new Set(
			occurrences.map((occ) => resourceNames.get(occ.resource_id) ?? ""),
		),
	].filter(Boolean);

	const when = first
		? occurrences.length > 1
			? t("ensimmainenAikaJaMuut", "{{first}} + {{count}} muuta", {
					first: formatRange(first.start_time, first.end_time),
					count: occurrences.length - 1,
				})
			: formatRange(first.start_time, first.end_time)
		: t("eiTiettyjAikoja", "Ei tiettyjä aikoja");

	return (
		<EntityCard
			to="/reservations/$id"
			params={{ id: reservation.id }}
			title={reservation.title}
			meta={
				<>
					<span className="tabular-nums">{when}</span>
					{resources.length > 0 && (
						<>
							{" "}
							{"·"} {resources.join(", ")}
						</>
					)}
				</>
			}
			badges={
				<>
					<ReservationStatusChip status={reservation.status} />
					{reservation.source === "outlook" && <OutlookBadge />}
				</>
			}
		/>
	);
}
