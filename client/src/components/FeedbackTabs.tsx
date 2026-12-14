import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useIsAdmin } from "#/hooks/useAuth";
import { useFeedbackCounts } from "#/hooks/useFeedback";

const tabClass =
	"focus-ring inline-flex h-9 items-center gap-2 rounded-md px-3 text-sm font-medium transition-colors";

/**
 * Switches between the feedback pages (bug reports, survey, booking feedback), with their open
 * counts. Moderators only have the booking feedback, so they see no tabs.
 */
export function FeedbackTabs() {
	const { t } = useTranslation();
	const { isAdmin } = useIsAdmin();
	const { data: counts } = useFeedbackCounts({ enabled: true });
	if (!isAdmin) return null;
	const tabs = [
		{
			to: "/admin/feedback/bugs" as const,
			label: t("virheilmoitukset", "Virheilmoitukset"),
			count: counts?.bug_reports_open ?? 0,
		},
		{
			to: "/admin/feedback/surveys" as const,
			label: t("tyytyvaisyyskysely", "Tyytyväisyyskysely"),
			count: counts?.surveys_unread ?? 0,
		},
		{
			to: "/admin/feedback/reservations" as const,
			label: t("varaustenPalaute", "Varausten palaute"),
			count: counts?.reservation_feedback_open ?? 0,
		},
	];
	return (
		<nav
			aria-label={t("palaute", "Palaute")}
			className="flex flex-wrap gap-1 rounded-md border border-stone-300 bg-stone-100 p-1 w-fit dark:border-stone-700 dark:bg-stone-900"
		>
			{tabs.map((tab) => (
				<Link
					key={tab.to}
					to={tab.to}
					className={tabClass}
					// Colours only in the state props: both in className would leave the winner to
					// the CSS order, which hid the active tab's label
					activeProps={{
						className:
							"bg-stone-800 text-stone-100 dark:bg-stone-200 dark:text-stone-900",
						"aria-current": "page",
					}}
					inactiveProps={{
						className:
							"text-stone-800 hover:bg-stone-200 dark:text-stone-200 dark:hover:bg-stone-800",
					}}
				>
					{tab.label}
					{tab.count > 0 && (
						<>
							<span
								aria-hidden="true"
								className="min-w-5 rounded-full bg-accent px-1.5 text-center text-xs leading-5 font-semibold tabular-nums text-surface"
							>
								{tab.count > 99 ? "99+" : tab.count}
							</span>
							<span className="sr-only">
								{t("avoimiaCount", "{{count}} avointa", { count: tab.count })}
							</span>
						</>
					)}
				</Link>
			))}
		</nav>
	);
}
