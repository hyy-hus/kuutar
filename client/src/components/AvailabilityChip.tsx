import { AlertOctagon, CircleCheck, Clock } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useDateFormatter } from "#/utils/date";
import type { Availability } from "#/utils/resourceAvailability";
import { StatusChip } from "./StatusChip";

/** A time later today as a clock time, a later day with its date */
export function useFormatUntil() {
	const { formatTime, formatDate } = useDateFormatter();
	return (until: Date, now: Date) =>
		until.toDateString() === now.toDateString()
			? formatTime(until)
			: formatDate(until);
}

/** One-line description of a resource's availability, e.g. "Free until 14:00" */
export function useAvailabilityText() {
	const { t } = useTranslation();
	const formatUntil = useFormatUntil();
	return (availability: Availability, now: Date): string => {
		switch (availability.kind) {
			case "free":
				return availability.until
					? t("vapaaAsti", "Vapaa klo {{time}} asti", {
							time: formatUntil(availability.until, now),
						})
					: t("vapaaLoppupaivan", "Vapaa loppupäivän");
			case "freeBlock":
				return t("vapaaVuoroAsti", "Vapaa vuoro klo {{time}} asti", {
					time: formatUntil(availability.until, now),
				});
			case "busy":
				return t("varattuAsti", "Varattu klo {{time}} asti", {
					time: formatUntil(availability.until, now),
				});
			case "restricted":
				return t("rajoitusAsti", "Rajoitus klo {{time}} asti", {
					time: formatUntil(availability.until, now),
				});
			case "noBlock":
				return availability.nextAt
					? t("seuraavaVuoroKlo", "Seuraava vuoro klo {{time}}", {
							time: formatUntil(availability.nextAt, now),
						})
					: t("eiVapaitaVuorojaTanaan", "Ei vapaita vuoroja tänään");
		}
	};
}

/**
 * Badge for a resource's state right now: free, busy or restricted. Nothing for a
 * blocks-only resource between blocks, where "taken" would be misleading.
 */
export function AvailabilityChip({
	availability,
	now,
}: {
	availability?: Availability;
	now: Date;
}) {
	const { t } = useTranslation();
	const describe = useAvailabilityText();
	if (!availability || availability.kind === "noBlock") return null;
	const title = describe(availability, now);

	if (availability.kind === "free" || availability.kind === "freeBlock") {
		return (
			<span title={title}>
				<StatusChip variant="success" icon={CircleCheck}>
					{t("vapaaNyt", "Vapaa nyt")}
				</StatusChip>
			</span>
		);
	}
	return availability.kind === "busy" ? (
		<StatusChip variant="neutral" icon={Clock}>
			{title}
		</StatusChip>
	) : (
		<StatusChip variant="warning" icon={AlertOctagon}>
			{title}
		</StatusChip>
	);
}
