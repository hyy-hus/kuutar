import { Link } from "@tanstack/react-router";
import { ChevronRight, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { AuditEvent } from "#/hooks/useAudit";
import { auditLabel, auditTargetLink } from "#/utils/auditAction";
import { useDateFormatter } from "#/utils/date";
import { StatusChip } from "./StatusChip";

type Person = NonNullable<AuditEvent["actor"]>;

function personName(person: Person, removed: string): string {
	return person.name || person.email || removed;
}

export interface AuditEventListProps {
	events: AuditEvent[];
}

/**
 * Audit log rows, newest first: time, who, what, on what, and whether it failed. Each row opens
 * to show the route, the names of the fields sent (never their values), the IP and the browser.
 */
export function AuditEventList({ events }: AuditEventListProps) {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const removed = t("poistettuKayttaja", "Poistettu käyttäjä");

	return (
		<ul className="divide-y divide-stone-200 overflow-hidden rounded-md border-2 border-stone-800 bg-stone-50 dark:divide-stone-800 dark:border-stone-300 dark:bg-stone-900">
			{events.map((event) => {
				const label = auditLabel(event.method, event.route, event.status);
				const target = auditTargetLink(event.target_type, event.target_id);
				const failed = event.status >= 400;
				const actor = event.actor
					? personName(event.actor, removed)
					: t("tuntematon", "Tuntematon");
				return (
					<li key={event.id}>
						<details className="group">
							<summary className="focus-ring flex cursor-pointer list-none flex-col gap-1 px-4 py-3 hover:bg-stone-100 sm:flex-row sm:items-center sm:gap-4 dark:hover:bg-stone-800/60 [&::-webkit-details-marker]:hidden">
								<ChevronRight
									size={14}
									aria-hidden="true"
									className="hidden shrink-0 text-stone-500 transition-transform group-open:rotate-90 sm:block"
								/>
								<time
									dateTime={event.at}
									className="shrink-0 text-xs tabular-nums text-stone-600 sm:w-36 dark:text-stone-400"
								>
									{formatDateTime(event.at)}
								</time>
								<div className="min-w-0 flex-1 space-y-0.5">
									<p className="text-sm">
										<span className="font-medium">
											{event.impersonator
												? t(
														"kayttajanaToimien",
														"{{admin}} käyttäjänä {{user}}",
														{
															admin: personName(event.impersonator, removed),
															user: actor,
														},
													)
												: actor}
										</span>{" "}
										<span className="text-stone-700 dark:text-stone-300">
											{label
												? t(label.key, label.fallback)
												: `${event.method} ${event.route}`}
										</span>
									</p>
									{event.target_id && (
										<p className="truncate text-xs text-stone-600 dark:text-stone-400">
											{target ? (
												<Link
													to={target.to}
													params={target.params}
													className="focus-ring rounded-sm text-accent underline-offset-2 hover:underline"
												>
													{event.target_label || event.target_id}
												</Link>
											) : (
												<span className="font-mono">
													{event.target_label || event.target_id}
												</span>
											)}
										</p>
									)}
								</div>
								{failed && (
									<StatusChip variant="danger" icon={TriangleAlert}>
										{t("epaonnistuiKoodi", "Epäonnistui ({{status}})", {
											status: event.status,
										})}
									</StatusChip>
								)}
							</summary>
							<dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 border-t border-stone-200 bg-stone-100 px-4 py-3 text-xs sm:pl-[3.25rem] dark:border-stone-800 dark:bg-stone-950/40">
								<dt className="text-stone-600 dark:text-stone-400">
									{t("pyynto", "Pyyntö")}
								</dt>
								<dd className="break-all font-mono">
									{event.method} {event.route} → {event.status}
								</dd>
								<dt className="text-stone-600 dark:text-stone-400">
									{t("lahetetytKentat", "Lähetetyt kentät")}
								</dt>
								<dd className="break-all font-mono">
									{event.fields.length > 0 ? event.fields.join(", ") : "–"}
								</dd>
								<dt className="text-stone-600 dark:text-stone-400">
									{t("ipOsoite", "IP-osoite")}
								</dt>
								<dd className="font-mono">{event.ip || "–"}</dd>
								<dt className="text-stone-600 dark:text-stone-400">
									{t("selain", "Selain")}
								</dt>
								<dd className="break-all">{event.user_agent || "–"}</dd>
								{event.actor?.email && (
									<>
										<dt className="text-stone-600 dark:text-stone-400">
											{t("tekija", "Tekijä")}
										</dt>
										<dd className="break-all">{event.actor.email}</dd>
									</>
								)}
							</dl>
						</details>
					</li>
				);
			})}
		</ul>
	);
}
