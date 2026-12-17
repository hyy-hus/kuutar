import { Link } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import type { BlockedAddress } from "#/hooks/useEmailDelivery";
import { useDateFormatter } from "#/utils/date";

const linkClass =
	"focus-ring rounded-sm text-xs text-accent underline-offset-2 hover:underline";

/**
 * Addresses Kuutar no longer emails because the receiving server said they do not exist:
 * whose they are, why, and how many emails were left unsent. Removing a block lets the
 * address be tried again.
 */
export function BlockedAddressList({
	blocks,
	onRemove,
	removing,
}: {
	blocks: BlockedAddress[];
	onRemove: (email: string) => void;
	/** The address whose block is being removed */
	removing?: string;
}) {
	const { t } = useTranslation();
	const { formatDateOnly } = useDateFormatter();

	return (
		<ul className="divide-y divide-line-subtle rounded-md border border-line-subtle bg-surface-raised">
			{blocks.map((block) => (
				<li
					key={block.email}
					className="flex flex-wrap items-start justify-between gap-3 p-3 text-sm"
				>
					<div className="min-w-0 space-y-1">
						<p className="font-mono font-semibold break-all">{block.email}</p>
						<p className="text-stone-700 dark:text-stone-300">
							{t("estettyPaivays", "Estetty {{date}}", {
								date: formatDateOnly(block.blocked_at),
							})}
							{" · "}
							{t("lahettamattaJaanyt", "{{count}} viestiä lähettämättä", {
								count: block.skipped,
							})}
						</p>
						{block.details && (
							<p className="font-mono text-xs break-all text-stone-600 dark:text-stone-400">
								{block.details}
							</p>
						)}
						<div className="flex flex-wrap gap-x-4 gap-y-1">
							{block.user_id ? (
								<Link
									to="/admin/users/$id"
									params={{ id: block.user_id }}
									className={linkClass}
								>
									{block.user_name ?? t("kayttaja", "Käyttäjä")}
								</Link>
							) : (
								<span className="text-xs text-stone-600 dark:text-stone-400">
									{t("eiKayttajatilia", "Ei käyttäjätiliä")}
								</span>
							)}
							{block.contact_reservations > 0 && (
								<span className="text-xs text-stone-600 dark:text-stone-400">
									{t(
										"yhteyshenkilonaVarauksissa",
										"Yhteyshenkilönä {{count}} varauksessa",
										{ count: block.contact_reservations },
									)}
								</span>
							)}
						</div>
					</div>
					<Button
						variant="outline"
						size="sm"
						onClick={() => onRemove(block.email)}
						disabled={removing === block.email}
						className="gap-2"
					>
						{removing === block.email && (
							<Loader2 className="animate-spin" size={14} />
						)}
						<span>{t("poistaEsto", "Poista esto")}</span>
					</Button>
				</li>
			))}
		</ul>
	);
}
