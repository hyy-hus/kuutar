import { CalendarPlus, Check, Copy, Loader2, RefreshCw } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { apiBaseUrl } from "#/api/client";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { FormSection } from "#/components/FormSection";
import { Input } from "#/components/Input";
import { useCalendarFeed, useResetCalendarFeed } from "#/hooks/useCalendarFeed";
import { calendarFeedUrl, webcalUrl } from "#/utils/calendarFeed";

/**
 * The user's personal calendar feed (#31): a secret link calendar apps subscribe to, with
 * copy, open-in-app and reset. Only for the user's own account, never while an admin acts
 * as them.
 */
export function CalendarFeedSection() {
	const { t } = useTranslation();
	const inputId = useId();
	const { data, isLoading, isError } = useCalendarFeed();
	const reset = useResetCalendarFeed();
	const [copied, setCopied] = useState(false);
	const url = data ? calendarFeedUrl(apiBaseUrl, data.token) : "";

	const copy = async () => {
		try {
			await navigator.clipboard.writeText(url);
			setCopied(true);
			setTimeout(() => setCopied(false), 2000);
		} catch {
			// Clipboard can be blocked; the link stays selectable in the field
		}
	};

	const handleReset = () => {
		if (
			confirm(
				t(
					"vahvistaKalenterilinkinUusiminen",
					"Nykyinen linkki lakkaa toimimasta, ja kalenterisovelluksiin pitää lisätä uusi linkki. Jatketaanko?",
				),
			)
		) {
			setCopied(false);
			reset.mutate();
		}
	};

	return (
		<FormSection
			title={t("kalenterilinkki", "Kalenterilinkki")}
			description={t(
				"kalenterilinkkiKuvaus",
				"Tilaa varauksesi kalenterisovellukseen, esimerkiksi Google-, Apple- tai Outlook-kalenteriin. Kalenterissa näkyvät vahvistetut ja odottavat varauksesi, ja se päivittyy itsestään.",
			)}
		>
			{isError ? (
				<Callout variant="danger">
					{t(
						"kalenterilinkinHakuEpaonnistui",
						"Kalenterilinkin hakeminen epäonnistui.",
					)}
				</Callout>
			) : isLoading || !data ? (
				<div className="flex items-center gap-2 text-sm text-stone-600 dark:text-stone-400">
					<Loader2 size={16} className="animate-spin" aria-hidden="true" />
					<span>{t("ladataan", "Ladataan...")}</span>
				</div>
			) : (
				<>
					<div className="space-y-1">
						<label
							htmlFor={inputId}
							className="text-sm font-medium text-stone-900 dark:text-stone-100"
						>
							{t("tilauslinkki", "Tilauslinkki")}
						</label>
						<div className="flex flex-wrap gap-2">
							<Input
								id={inputId}
								readOnly
								value={url}
								onFocus={(e) => e.currentTarget.select()}
								className="min-w-0 flex-1 font-mono text-xs"
							/>
							<Button type="button" variant="outline" onClick={copy}>
								{copied ? (
									<Check size={16} aria-hidden="true" />
								) : (
									<Copy size={16} aria-hidden="true" />
								)}
								<span>
									{copied
										? t("kopioitu", "Kopioitu")
										: t("kopioiLinkki", "Kopioi linkki")}
								</span>
							</Button>
						</div>
						<p className="text-xs text-stone-600 dark:text-stone-400">
							{t(
								"kalenterilinkkiYksityinen",
								"Kuka tahansa, jolla on linkki, näkee varauksesi. Älä jaa sitä. Jos linkki on päätynyt muille, luo uusi.",
							)}
						</p>
					</div>
					<div className="flex flex-wrap gap-2">
						<Button variant="outline" size="sm" asChild>
							<a href={webcalUrl(url)}>
								<CalendarPlus size={16} aria-hidden="true" />
								<span>
									{t(
										"avaaKalenterisovelluksessa",
										"Avaa kalenterisovelluksessa",
									)}
								</span>
							</a>
						</Button>
						<Button
							type="button"
							variant="ghost"
							size="sm"
							onClick={handleReset}
							disabled={reset.isPending}
						>
							<RefreshCw size={16} aria-hidden="true" />
							<span>{t("luoUusiLinkki", "Luo uusi linkki")}</span>
						</Button>
					</div>
					{reset.error && (
						<Callout variant="danger">{reset.error.message}</Callout>
					)}
				</>
			)}
		</FormSection>
	);
}
