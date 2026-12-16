import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { FailedEmail } from "#/hooks/useEmailDelivery";
import { useDateFormatter } from "#/utils/date";
import { emailKindLabel } from "./emailLabels";

const linkClass =
	"focus-ring rounded-sm text-xs text-accent underline-offset-2 hover:underline";

/**
 * Emails that could not be delivered, newest first: the address, what the email was, the
 * receiving server's reply and links to the account and the booking it concerned.
 */
export function EmailFailureList({ failures }: { failures: FailedEmail[] }) {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();

	return (
		<ul className="divide-y divide-line-subtle rounded-md border border-line-subtle bg-surface-raised">
			{failures.map((failure) => (
				<li key={failure.id} className="space-y-1 p-3 text-sm">
					<div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
						<span className="font-mono font-semibold break-all">
							{failure.recipient}
							{failure.role === "cc" && (
								<span className="ml-2 font-sans text-xs font-normal text-stone-600 dark:text-stone-400">
									{t("kopioYhteyshenkilolle", "kopio yhteyshenkilölle")}
								</span>
							)}
						</span>
						<span className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
							{formatDateTime(failure.sent_at)}
						</span>
					</div>
					<p className="text-stone-800 dark:text-stone-200">
						{emailKindLabel(t, failure.kind)}
						{" · "}
						{failure.subject}
					</p>
					{failure.details && (
						<p className="font-mono text-xs break-all text-stone-600 dark:text-stone-400">
							{failure.details}
						</p>
					)}
					<div className="flex flex-wrap gap-x-4 gap-y-1">
						{failure.user_id && (
							<Link
								to="/admin/users/$id"
								params={{ id: failure.user_id }}
								className={linkClass}
							>
								{failure.user_name ?? t("kayttaja", "Käyttäjä")}
							</Link>
						)}
						{failure.reservation_id && (
							<Link
								to="/reservations/$id"
								params={{ id: failure.reservation_id }}
								className={linkClass}
							>
								{t("avaaVaraus", "Avaa varaus")}
							</Link>
						)}
					</div>
				</li>
			))}
		</ul>
	);
}
