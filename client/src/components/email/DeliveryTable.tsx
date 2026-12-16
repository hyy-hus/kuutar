import { useTranslation } from "react-i18next";
import type { DeliveryCounts } from "#/hooks/useEmailDelivery";
import { formatDeliveryTime, percentOf } from "#/utils/deliveryTime";

export interface DeliveryTableRow {
	key: string;
	label: string;
	counts: DeliveryCounts;
}

/**
 * Delivery figures per row (an email kind or a recipient domain): sent, delivered, failed,
 * waiting, slow and the median delivery time. Scrolls sideways on narrow screens.
 */
export function DeliveryTable({
	rows,
	caption,
	firstColumn,
}: {
	rows: DeliveryTableRow[];
	/** Read by screen readers only; the panel's heading names it visually */
	caption: string;
	firstColumn: string;
}) {
	const { t, i18n } = useTranslation();
	const locale = i18n.resolvedLanguage ?? i18n.language;
	const thBase =
		"px-3 py-2 text-xs font-medium text-stone-600 dark:text-stone-400 whitespace-nowrap";
	const th = `${thBase} text-right`;
	const td = "px-3 py-2 text-right tabular-nums whitespace-nowrap";

	return (
		<div className="overflow-x-auto">
			<table className="w-full text-sm">
				<caption className="sr-only">{caption}</caption>
				<thead>
					<tr className="border-b border-line-subtle">
						<th scope="col" className={`${thBase} text-left`}>
							{firstColumn}
						</th>
						<th scope="col" className={th}>
							{t("lahetetty", "Lähetetty")}
						</th>
						<th scope="col" className={th}>
							{t("perilla", "Perillä")}
						</th>
						<th scope="col" className={th}>
							{t("epaonnistui", "Epäonnistui")}
						</th>
						<th scope="col" className={th}>
							{t("odottaa", "Odottaa")}
						</th>
						<th scope="col" className={th}>
							{t("yli10min", "Yli 10 min")}
						</th>
						<th scope="col" className={th}>
							{t("mediaaniaika", "Mediaaniaika")}
						</th>
					</tr>
				</thead>
				<tbody className="divide-y divide-line-subtle">
					{rows.map(({ key, label, counts }) => {
						const delivered = percentOf(counts.delivered, counts.sent);
						return (
							<tr key={key}>
								<th
									scope="row"
									className="px-3 py-2 text-left font-medium text-stone-900 dark:text-stone-100"
								>
									{label}
								</th>
								<td className={td}>{counts.sent}</td>
								<td className={td}>
									{counts.delivered}
									{delivered != null && (
										<span className="ml-1 text-xs text-stone-600 dark:text-stone-400">
											({delivered} %)
										</span>
									)}
								</td>
								<td
									className={`${td} ${counts.failed > 0 ? "font-semibold" : ""}`}
								>
									{counts.failed}
								</td>
								<td className={td}>{counts.pending + counts.unknown}</td>
								<td
									className={`${td} ${counts.slow > 0 ? "font-semibold" : ""}`}
								>
									{counts.slow}
								</td>
								<td className={td}>
									{formatDeliveryTime(counts.median_seconds, locale) ?? "–"}
								</td>
							</tr>
						);
					})}
				</tbody>
			</table>
		</div>
	);
}
