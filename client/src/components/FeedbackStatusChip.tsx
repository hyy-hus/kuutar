import { CheckCircle2, CircleDot } from "lucide-react";
import { useTranslation } from "react-i18next";
import { StatusChip } from "./StatusChip";

/** Open (warning) or handled (success) state of a feedback item */
export function FeedbackStatusChip({ handled }: { handled: boolean }) {
	const { t } = useTranslation();
	return handled ? (
		<StatusChip variant="success" icon={CheckCircle2}>
			{t("kasitelty", "Käsitelty")}
		</StatusChip>
	) : (
		<StatusChip variant="warning" icon={CircleDot}>
			{t("avoin", "Avoin")}
		</StatusChip>
	);
}
