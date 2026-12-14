import { Link } from "@tanstack/react-router";
import { CalendarX, Pencil } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useDateFormatter } from "#/utils/date";
import { Button } from "./Button";
import { CancelReservationDialog } from "./CancelReservationDialog";

interface OccurrenceActionsProps {
	reservationId: string;
	reservationTitle: string;
	occurrence: { id: string; start_time: string; end_time: string };
	/** Cancels only this time of the series, with the reason for the email */
	onCancel: (reason: string) => Promise<unknown>;
}

/** Edit or cancel one time of a recurring reservation without touching the rest of the series */
export function OccurrenceActions({
	reservationId,
	reservationTitle,
	occurrence,
	onCancel,
}: OccurrenceActionsProps) {
	const { t } = useTranslation();
	const { formatRange } = useDateFormatter();
	const when = formatRange(occurrence.start_time, occurrence.end_time);

	return (
		<span className="flex gap-1">
			<Button variant="ghost" size="sm" className="gap-1" asChild>
				<Link
					to="/reservations/edit/$id"
					params={{ id: reservationId }}
					search={{ occurrence: occurrence.id }}
					aria-label={t("muokkaaAikaaX", "Muokkaa aikaa {{when}}", { when })}
				>
					<Pencil size={14} aria-hidden="true" />
					<span>{t("muokkaaTataAikaa", "Muokkaa tätä aikaa")}</span>
				</Link>
			</Button>
			<CancelReservationDialog
				reservationId={reservationId}
				reservationTitle={reservationTitle}
				onConfirm={onCancel}
				title={t("peruTamaAika", "Peru tämä aika")}
				description={t(
					"vahvistaAjanPeruutus",
					"Perutaanko varauksen {{title}} aika {{when}}? Muut sarjan ajat pysyvät ennallaan, ja varaajalle lähetetään ilmoitus.",
					{ title: reservationTitle, when },
				)}
				trigger={
					<Button
						variant="ghost"
						size="sm"
						className="gap-1"
						aria-label={t("peruAikaX", "Peru aika {{when}}", { when })}
					>
						<CalendarX size={14} aria-hidden="true" />
						<span>{t("peruTamaAika", "Peru tämä aika")}</span>
					</Button>
				}
			/>
		</span>
	);
}
