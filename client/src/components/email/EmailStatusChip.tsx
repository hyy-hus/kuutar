import { AlertTriangle, Check, Clock, HelpCircle } from "lucide-react";
import { useTranslation } from "react-i18next";
import { StatusChip } from "#/components/StatusChip";

/** What happened to one sent email: delivered, failed, still waiting, or not known */
export function EmailStatusChip({ status }: { status: string }) {
	const { t } = useTranslation();
	switch (status) {
		case "delivered":
			return (
				<StatusChip variant="success" icon={Check}>
					{t("perilla", "Perillä")}
				</StatusChip>
			);
		case "failed":
			return (
				<StatusChip variant="danger" icon={AlertTriangle}>
					{t("epaonnistui", "Epäonnistui")}
				</StatusChip>
			);
		case "accepted":
			return (
				<StatusChip variant="neutral" icon={Clock}>
					{t("odottaa", "Odottaa")}
				</StatusChip>
			);
		default:
			return (
				<StatusChip variant="neutral" icon={HelpCircle}>
					{t("eiTiedossa", "Ei tiedossa")}
				</StatusChip>
			);
	}
}
