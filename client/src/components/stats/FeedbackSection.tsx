import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { FeedbackStats } from "#/hooks/useStats";
import {
	formatPercent,
	formatRating,
	formatWait,
	ratingRows,
	type StatsBucket,
} from "#/utils/statsUtils";
import { BarList, CountTrendChart, RatingTrendChart } from "./Charts";
import { EmptyNote, Panel, SectionHeading, StatCard } from "./StatsPanel";

const GRID = "grid grid-cols-2 lg:grid-cols-4 gap-4";
const ROW = "grid grid-cols-1 lg:grid-cols-2 gap-4";
const NOTE = "text-xs text-stone-600 dark:text-stone-400";

/** Ratings 5 → 1 as bars */
function Distribution({ distribution }: { distribution: number[] }) {
	const { t } = useTranslation();
	return (
		<BarList
			rows={ratingRows(distribution).map((r) => ({
				key: String(r.rating),
				label: t("arvosanaN", "Arvosana {{rating}}", { rating: r.rating }),
				value: r.count,
				muted: r.count === 0,
				detail: t("vastaustaCount", "{{count}} vastausta", { count: r.count }),
			}))}
		/>
	);
}

/**
 * Feedback from users in the period: bug reports, the satisfaction survey and booking feedback.
 * Admins only; the server leaves it out for everyone else.
 */
export function FeedbackSection({
	stats,
	bucket,
}: {
	stats: FeedbackStats;
	bucket: StatsBucket;
}) {
	const { t, i18n } = useTranslation();
	const { bug_reports: bugs, survey, bookings } = stats;
	const lang = i18n.language;
	const outOfFive = (avg: number | null | undefined) =>
		avg == null ? "–" : `${formatRating(avg, lang)} / 5`;
	const anyRatings = stats.trend.some(
		(p) => p.booking_answers > 0 || p.survey_answers > 0,
	);

	return (
		<div className="space-y-4">
			<div className="space-y-1">
				<SectionHeading>{t("palaute", "Palaute")}</SectionHeading>
				<p className={NOTE}>
					{t(
						"palauteTilastotOhje",
						"Varausten palaute koskee jaksolla päättyneitä varauksia valituilla resursseilla. Virheilmoitukset ja kyselyvastaukset lasketaan jättöpäivän mukaan, eikä resurssisuodatin vaikuta niihin.",
					)}
				</p>
			</div>

			<div className={GRID}>
				<StatCard
					label={t("varaustenArvosana", "Varausten arvosana")}
					value={outOfFive(bookings.average_rating)}
					hint={
						bookings.requested
							? t(
									"vastauksiaJaVastausprosentti",
									"{{count}} vastausta · {{percent}} vastasi",
									{
										count: bookings.answered,
										percent: formatPercent(
											bookings.answered / bookings.requested,
											lang,
										),
									},
								)
							: t("vastaustaCount", "{{count}} vastausta", { count: 0 })
					}
				/>
				<StatCard
					label={t("kyselynArvosana", "Kyselyn arvosana")}
					value={outOfFive(survey.average_rating)}
					hint={t("vastaustaCount", "{{count}} vastausta", {
						count: survey.answered,
					})}
				/>
				<StatCard
					label={t("ongelmatJaVahingot", "Ongelmat ja vahingot")}
					value={bookings.with_issues + bookings.with_damage}
					hint={t(
						"ongelmiaJaVahinkoja",
						"ongelmia {{issues}} · vahinkoja {{damage}}",
						{ issues: bookings.with_issues, damage: bookings.with_damage },
					)}
				/>
				<StatCard
					label={t("virheilmoitukset", "Virheilmoitukset")}
					value={bugs.received}
					hint={
						bugs.median_handling_hours != null
							? t("kasittelyaikaMediaani", "käsittely mediaani {{time}}", {
									time: formatWait(bugs.median_handling_hours, lang),
								})
							: undefined
					}
				/>
			</div>

			<div className={ROW}>
				<Panel title={t("arviotAjanMittaan", "Arvosanat ajan mittaan")}>
					{anyRatings ? (
						<RatingTrendChart data={stats.trend} bucket={bucket} />
					) : (
						<EmptyNote>
							{t("eiVastauksiaJaksolla", "Ei vastauksia tällä jaksolla.")}
						</EmptyNote>
					)}
				</Panel>
				<Panel title={t("kasittelyaOdottaa", "Käsittelyä odottaa nyt")}>
					<p className={NOTE}>
						{t(
							"kasittelyaOdottaaOhje",
							"Tilanne nyt jaksosta riippumatta. Varausten palautteesta mukana ne, joissa on ongelmia, vahinkoja tai kommentteja.",
						)}
					</p>
					<ul className="divide-y divide-stone-200 dark:divide-stone-800 text-sm">
						{[
							{
								to: "/admin/feedback/bugs" as const,
								label: t("avoimetVirheilmoitukset", "Avoimet virheilmoitukset"),
								count: bugs.open_now,
							},
							{
								to: "/admin/feedback/surveys" as const,
								label: t(
									"lukemattomatKyselyvastaukset",
									"Lukemattomat kyselyvastaukset",
								),
								count: survey.unread_now,
							},
							{
								to: "/admin/feedback/reservations" as const,
								label: t(
									"kasittelemattomatVarauspalautteet",
									"Käsittelemätön varausten palaute",
								),
								count: bookings.unhandled_now,
							},
						].map((row) => (
							<li
								key={row.to}
								className="flex items-center justify-between gap-2 py-2"
							>
								<Link
									to={row.to}
									className="focus-ring rounded-sm font-medium text-purple-700 underline-offset-2 hover:underline dark:text-purple-300"
								>
									{row.label}
								</Link>
								<span className="font-mono tabular-nums text-stone-900 dark:text-stone-100">
									{row.count}
								</span>
							</li>
						))}
					</ul>
				</Panel>
			</div>

			<div className={ROW}>
				<Panel title={t("varaustenPalaute", "Varausten palaute")}>
					{!stats.booking_feedback_enabled && (
						<p className={NOTE}>
							{t(
								"varaustenPalauteEiKaytossa",
								"Palautteen kysyminen varauksista ei ole nyt käytössä.",
							)}
						</p>
					)}
					{bookings.requested ? (
						<>
							<p className={NOTE}>
								{[
									t("kysyttiinN", "kysytty {{count}} varauksesta", {
										count: bookings.requested,
									}),
									t("ohitettiinN", "{{count}} ohitti", {
										count: bookings.dismissed,
									}),
									bookings.average_attendees != null
										? t(
												"osallistujiaYhteensa",
												"osallistujia {{total}}, keskim. {{avg}}",
												{
													total: bookings.attendees_total,
													avg: Math.round(bookings.average_attendees),
												},
											)
										: null,
								]
									.filter(Boolean)
									.join(" · ")}
							</p>
							<Distribution distribution={bookings.distribution} />
						</>
					) : (
						<EmptyNote>
							{t("eiVastauksiaJaksolla", "Ei vastauksia tällä jaksolla.")}
						</EmptyNote>
					)}
				</Panel>
				<Panel title={t("tyytyvaisyyskysely", "Tyytyväisyyskysely")}>
					{!stats.survey_enabled && (
						<p className={NOTE}>
							{t("kyselyEiKaytossa", "Kysely ei ole nyt käytössä.")}
						</p>
					)}
					{survey.answered + survey.dismissed ? (
						<>
							<p className={NOTE}>
								{[
									t("ohitettiinN", "{{count}} ohitti", {
										count: survey.dismissed,
									}),
									t(
										"kirjallistaPalautettaN",
										"{{count}} kirjoitti palautetta",
										{
											count: survey.with_text,
										},
									),
								].join(" · ")}
							</p>
							<Distribution distribution={survey.distribution} />
						</>
					) : (
						<EmptyNote>
							{t("eiVastauksiaJaksolla", "Ei vastauksia tällä jaksolla.")}
						</EmptyNote>
					)}
				</Panel>
			</div>

			<div className={ROW}>
				<Panel
					title={t("palauteResursseittain", "Varausten palaute resursseittain")}
				>
					<p className={NOTE}>
						{t(
							"palauteResursseittainOhje",
							"Palkki näyttää arvosanojen keskiarvon. Ongelma, jota ei ole kohdistettu resurssiin, lasketaan varauksen jokaiselle resurssille.",
						)}
					</p>
					{bookings.resources.length ? (
						<BarList
							rows={bookings.resources.map((r) => ({
								key: r.resource_id,
								label: r.resource_name,
								value: r.average_rating ?? 0,
								detail: [
									outOfFive(r.average_rating),
									t("vastaustaCount", "{{count}} vastausta", {
										count: r.answers,
									}),
									r.issues
										? t("ongelmaaCount", "{{count}} ongelmaa", {
												count: r.issues,
											})
										: null,
									r.damage
										? t("vahinkoaCount", "{{count}} vahinkoa", {
												count: r.damage,
											})
										: null,
								]
									.filter(Boolean)
									.join(" · "),
							}))}
						/>
					) : (
						<EmptyNote>
							{t("eiVastauksiaJaksolla", "Ei vastauksia tällä jaksolla.")}
						</EmptyNote>
					)}
				</Panel>
				<Panel
					title={t(
						"virheilmoituksetAjanMittaan",
						"Virheilmoitukset ajan mittaan",
					)}
				>
					<p className={NOTE}>
						{t(
							"virheilmoituksetYhteenveto",
							"kirjautumattomilta {{guests}} · vastausta pyysi {{reply}} · käsitelty {{handled}}",
							{
								guests: bugs.from_guests,
								reply: bugs.wants_reply,
								handled: bugs.handled,
							},
						)}
					</p>
					{bugs.received ? (
						<CountTrendChart
							data={stats.trend.map((p) => ({
								start: p.start,
								count: p.bug_reports,
							}))}
							bucket={bucket}
							label={t(
								"virheilmoituksetAjanMittaan",
								"Virheilmoitukset ajan mittaan",
							)}
							seriesName={t("virheilmoitukset", "Virheilmoitukset")}
						/>
					) : (
						<EmptyNote>
							{t(
								"eiVirheilmoituksiaJaksolla",
								"Jaksolla ei tullut virheilmoituksia.",
							)}
						</EmptyNote>
					)}
				</Panel>
			</div>
		</div>
	);
}
