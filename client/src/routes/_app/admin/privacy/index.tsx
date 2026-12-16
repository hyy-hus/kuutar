import { createFileRoute, Link } from "@tanstack/react-router";
import { Eraser, Loader2, Search, ShieldCheck, UserX } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { EmptyState } from "#/components/EmptyState";
import { Input } from "#/components/Input";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { MatchSnippet } from "#/components/privacy/MatchSnippet";
import {
	fieldLabel,
	mentionSourceLabel,
} from "#/components/privacy/privacyLabels";
import { StatusChip } from "#/components/StatusChip";
import {
	PRIVACY_MIN_QUERY,
	type PrivacyMention,
	useClearField,
	usePrivacySearch,
} from "#/hooks/usePrivacy";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";

interface PrivacySearch {
	q?: string;
}

export const Route = createFileRoute("/_app/admin/privacy/")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	validateSearch: (search: Record<string, unknown>): PrivacySearch => ({
		q: typeof search.q === "string" && search.q ? search.q : undefined,
	}),
	component: PrivacySearchPage,
});

function PrivacySearchPage() {
	const { t } = useTranslation();
	const search = Route.useSearch();
	const navigate = Route.useNavigate();
	const inputId = useId();
	const [text, setText] = useState(search.q ?? "");
	const q = search.q ?? "";
	const { data, isFetching, isError } = usePrivacySearch(q);
	const { formatDateOnly } = useDateFormatter();

	// The search follows typing after a pause, and lives in the URL so it can be reloaded
	useEffect(() => {
		const next = text.trim();
		if (next === q) return;
		const timer = setTimeout(
			() => navigate({ search: { q: next || undefined }, replace: true }),
			400,
		);
		return () => clearTimeout(timer);
	}, [text, q, navigate]);

	const tooShort = q.length > 0 && q.length < PRIVACY_MIN_QUERY;

	return (
		<PageContainer width="wide">
			<PageHeader title={t("henkilotiedot", "Henkilötiedot")} />
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t(
					"henkilotiedotKuvaus",
					"Hae nimellä, sähköpostilla tai puhelinnumerolla kaikki, mitä henkilöstä on tallennettu: käyttäjätilit (myös poistetut) sekä maininnat varauksissa, palautteissa ja vikailmoituksissa. Jokainen haku tallentuu tapahtumalokiin.",
				)}
			</p>

			<div className="space-y-1">
				<label htmlFor={inputId} className="text-sm font-medium">
					{t("haeHenkiloa", "Hae henkilöä")}
				</label>
				<div className="relative max-w-xl">
					<Search
						size={16}
						aria-hidden="true"
						className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-stone-500"
					/>
					<Input
						id={inputId}
						type="search"
						className="pl-9"
						value={text}
						autoComplete="off"
						onChange={(e) => setText(e.target.value)}
						placeholder={t("henkilotiedotHakuVihje", "Esim. aino@example.test")}
					/>
				</div>
				{tooShort && (
					<p className="text-xs text-stone-600 dark:text-stone-400">
						{t("vahintaanKolmeMerkkia", "Kirjoita vähintään kolme merkkiä.")}
					</p>
				)}
			</div>

			{!q || tooShort ? null : isFetching && !data ? (
				<div className="flex items-center gap-2 p-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} aria-hidden="true" />
					<span>{t("haetaan", "Haetaan...")}</span>
				</div>
			) : isError || !data ? (
				<Callout variant="danger">
					{t("henkilotietoHakuEpaonnistui", "Haku epäonnistui.")}
				</Callout>
			) : data.accounts.length === 0 && data.mentions.length === 0 ? (
				<EmptyState
					icon={ShieldCheck}
					title={t("eiHakutuloksia", "Ei hakutuloksia")}
				>
					{t(
						"henkilotiedotEiLoytynyt",
						"Hakusanaa ei löytynyt käyttäjätileistä eikä tallennetuista teksteistä.",
					)}
				</EmptyState>
			) : (
				<>
					<section className="space-y-3">
						<h2 className="text-lg font-semibold">
							{t("kayttajatilit", "Käyttäjätilit")}{" "}
							<span className="text-sm font-normal tabular-nums text-stone-600 dark:text-stone-400">
								({data.accounts.length})
							</span>
						</h2>
						{data.accounts.length === 0 ? (
							<p className="text-sm text-stone-600 dark:text-stone-400">
								{t("eiKayttajatileja", "Ei käyttäjätilejä.")}
							</p>
						) : (
							<ul className="space-y-2">
								{data.accounts.map((account) => (
									<li key={account.id}>
										<Link
											to="/admin/privacy/$id"
											params={{ id: account.id }}
											className="focus-ring hover-card flex flex-wrap items-center justify-between gap-2 rounded-md border border-line-subtle bg-surface-raised p-3"
										>
											<span>
												<span className="block text-sm font-bold">
													{account.name || account.email}
												</span>
												<span className="block text-xs text-stone-600 dark:text-stone-400">
													{account.name ? `${account.email} · ` : ""}
													{t("varauksiaMaara", "{{count}} varausta", {
														count: account.reservation_count,
													})}
												</span>
											</span>
											<span className="flex flex-wrap gap-1">
												{account.role === "admin" && (
													<StatusChip variant="info">
														{t("admin", "Ylläpitäjä")}
													</StatusChip>
												)}
												{account.anonymized_at ? (
													<StatusChip variant="neutral" icon={UserX}>
														{t("anonymisoituPvm", "Anonymisoitu {{date}}", {
															date: formatDateOnly(account.anonymized_at),
														})}
													</StatusChip>
												) : (
													account.deleted_at && (
														<StatusChip variant="neutral">
															{t("tiliPoistettu", "Poistettu {{date}}", {
																date: formatDateOnly(account.deleted_at),
															})}
														</StatusChip>
													)
												)}
											</span>
										</Link>
									</li>
								))}
							</ul>
						)}
					</section>

					<section className="space-y-3">
						<h2 className="text-lg font-semibold">
							{t("muutMaininnat", "Maininnat muualla")}{" "}
							<span className="text-sm font-normal tabular-nums text-stone-600 dark:text-stone-400">
								({data.mentions.length}
								{data.more_mentions ? "+" : ""})
							</span>
						</h2>
						<p className="text-sm text-stone-600 dark:text-stone-400">
							{t(
								"muutMaininnatKuvaus",
								"Kentät, joissa hakusana esiintyy, esimerkiksi yhteyshenkilönä toisen varauksessa tai vapaassa tekstissä. Tarkista, koskeeko maininta juuri tätä henkilöä.",
							)}
						</p>
						{data.more_mentions && (
							<Callout variant="warning">
								{t(
									"maininnatRajattu",
									"Näytetään {{count}} uusinta mainintaa. Tarkenna hakua nähdäksesi loput.",
									{ count: data.mentions.length },
								)}
							</Callout>
						)}
						{data.mentions.length === 0 ? (
							<p className="text-sm text-stone-600 dark:text-stone-400">
								{t("eiMainintoja", "Ei mainintoja.")}
							</p>
						) : (
							<ul className="divide-y divide-line-subtle rounded-md border border-line-subtle bg-surface-raised">
								{data.mentions.map((mention) => (
									<li
										key={`${mention.source}-${mention.id}-${mention.field}`}
										className="space-y-1 p-3 text-sm"
									>
										<div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
											<span className="font-semibold">
												{mentionSourceLabel(t, mention.source)}
												{" · "}
												{fieldLabel(t, mention.field)}
											</span>
											<span className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
												{formatDateOnly(mention.created_at)}
											</span>
										</div>
										<p className="text-stone-800 dark:text-stone-200">
											<MatchSnippet text={mention.text} query={q} />
										</p>
										<div className="flex flex-wrap items-center justify-between gap-2">
											<MentionLinks mention={mention} />
											<ClearFieldButton mention={mention} />
										</div>
									</li>
								))}
							</ul>
						)}
					</section>
				</>
			)}
		</PageContainer>
	);
}

/** Where to open a mention: its record, and the account it belongs to */
function MentionLinks({ mention }: { mention: PrivacyMention }) {
	const { t } = useTranslation();
	const linkClass =
		"focus-ring rounded-sm text-xs text-accent underline-offset-2 hover:underline";
	return (
		<div className="flex flex-wrap gap-x-4 gap-y-1">
			{mention.reservation_id && (
				<Link
					to="/reservations/$id"
					params={{ id: mention.reservation_id }}
					className={linkClass}
				>
					{t("avaaVaraus", "Avaa varaus")}
				</Link>
			)}
			{mention.source === "bug_report" && (
				<Link
					to="/admin/feedback/bugs/$id"
					params={{ id: mention.id }}
					className={linkClass}
				>
					{t("avaaVikailmoitus", "Avaa vikailmoitus")}
				</Link>
			)}
			{mention.source === "survey_response" && (
				<Link to="/admin/feedback/surveys" className={linkClass}>
					{t("avaaKyselyvastaukset", "Avaa kyselyvastaukset")}
				</Link>
			)}
			{mention.source === "outlook_sync_log" && (
				<Link to="/admin/outlook" className={linkClass}>
					{t("avaaOutlookSynkronointi", "Avaa Outlook-synkronointi")}
				</Link>
			)}
			{mention.user_id && (
				<Link
					to="/admin/privacy/$id"
					params={{ id: mention.user_id }}
					className={linkClass}
				>
					{t("tilinKaikkiTiedot", "Tilin kaikki tiedot")}
				</Link>
			)}
		</div>
	);
}

/** Clears the field for good after a confirmation, e.g. a name in someone else's notes */
function ClearFieldButton({ mention }: { mention: PrivacyMention }) {
	const { t } = useTranslation();
	const clear = useClearField();
	const field = fieldLabel(t, mention.field);
	const handleClick = () => {
		if (
			confirm(
				t(
					"vahvistaKentanTyhjennys",
					"Tyhjennetäänkö kenttä {{field}}? Tekstiä ei voi palauttaa.",
					{ field },
				),
			)
		)
			clear.mutate(mention);
	};
	return (
		<div className="flex items-center gap-2">
			{clear.isError && (
				<span role="alert" className="text-xs text-red-600 dark:text-red-400">
					{clear.error.message}
				</span>
			)}
			<Button
				variant="ghost"
				size="sm"
				onClick={handleClick}
				disabled={clear.isPending}
				aria-label={t("tyhjennaKentta", "Tyhjennä: {{field}}", { field })}
			>
				<Eraser size={14} aria-hidden="true" />
				<span>{t("tyhjenna", "Tyhjennä")}</span>
			</Button>
		</div>
	);
}
