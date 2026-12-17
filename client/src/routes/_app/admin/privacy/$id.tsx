import { createFileRoute, Link } from "@tanstack/react-router";
import { Download, Loader2, ScrollText, UserRound, UserX } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { AuditEventList } from "#/components/AuditEventList";
import { BackLink } from "#/components/BackLink";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { Chip } from "#/components/Chip";
import { DetailLayout } from "#/components/DetailLayout";
import { EmailStatusChip } from "#/components/email/EmailStatusChip";
import { emailKindLabel } from "#/components/email/emailLabels";
import { LANGUAGE_LABELS } from "#/components/LanguageSelect";
import { OutlookBadge } from "#/components/OutlookBadge";
import { AnonymizeDialog } from "#/components/privacy/AnonymizeDialog";
import { fieldLabel } from "#/components/privacy/privacyLabels";
import { ReservationStatusChip } from "#/components/ReservationStatusChip";
import { StatusChip } from "#/components/StatusChip";
import {
	type PrivacyReport,
	useAnonymizeUser,
	usePrivacyReport,
} from "#/hooks/usePrivacy";
import type { ReservationStatus } from "#/hooks/useReservations";
import { requireAdminGuard } from "#/utils/authGuard";
import { formatYYYYMMDD, useDateFormatter } from "#/utils/date";
import { describeUserAgent } from "#/utils/userAgent";

export const Route = createFileRoute("/_app/admin/privacy/$id")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: PrivacyReportPage,
});

/** Saves the report as a JSON file, for answering an access request */
function downloadReport(report: PrivacyReport) {
	const blob = new Blob([JSON.stringify(report, null, 2)], {
		type: "application/json",
	});
	const url = URL.createObjectURL(blob);
	const link = document.createElement("a");
	link.href = url;
	link.download = `kuutar-${report.profile.id}-${formatYYYYMMDD(new Date(report.generated_at))}.json`;
	link.click();
	URL.revokeObjectURL(url);
}

function PrivacyReportPage() {
	const { t } = useTranslation();
	const { id } = Route.useParams();
	const { data: report, isLoading, isError, refetch } = usePrivacyReport(id);
	const anonymize = useAnonymizeUser(id);
	const { formatDate, formatDateOnly, formatRange } = useDateFormatter();

	if (isLoading)
		return (
			<div className="flex items-center gap-2 p-8 text-stone-600 dark:text-stone-400">
				<Loader2 className="animate-spin" size={18} aria-hidden="true" />
				<span>{t("ladataan", "Ladataan...")}</span>
			</div>
		);
	if (isError || !report)
		return (
			<Callout variant="danger">
				{t(
					"henkilotietojenHakuEpaonnistui",
					"Henkilön tietojen hakeminen epäonnistui.",
				)}
			</Callout>
		);

	const { profile } = report;
	const outlookCount = report.reservations.filter(
		(r) => r.source === "outlook",
	).length;
	const now = Date.now();
	const upcomingCount = report.reservations.filter(
		(r) =>
			r.status !== "cancelled" &&
			!r.deleted_at &&
			r.source !== "outlook" &&
			r.last_end &&
			new Date(r.last_end).getTime() > now,
	).length;
	const language =
		LANGUAGE_LABELS[profile.language as keyof typeof LANGUAGE_LABELS] ??
		profile.language;

	return (
		<DetailLayout
			back={
				<BackLink to="/admin/privacy">
					{t("takaisinHenkilotietoihin", "Takaisin henkilötietoihin")}
				</BackLink>
			}
			title={profile.name || profile.email}
			subtitle={profile.name ? profile.email : undefined}
			status={
				profile.anonymized_at ? (
					<StatusChip variant="neutral" icon={UserX}>
						{t("anonymisoituPvm", "Anonymisoitu {{date}}", {
							date: formatDateOnly(profile.anonymized_at),
						})}
					</StatusChip>
				) : profile.deleted_at ? (
					<StatusChip variant="neutral">
						{t("tiliPoistettu", "Poistettu {{date}}", {
							date: formatDateOnly(profile.deleted_at),
						})}
					</StatusChip>
				) : undefined
			}
			actions={
				<>
					<Button onClick={() => downloadReport(report)}>
						<Download size={18} aria-hidden="true" />
						<span>{t("lataaJson", "Lataa JSON")}</span>
					</Button>
					{!profile.deleted_at && (
						<Button variant="outline" asChild>
							<Link to="/admin/users/$id" params={{ id: profile.id }}>
								<UserRound size={16} aria-hidden="true" />
								<span>{t("kayttajanSivu", "Käyttäjän sivu")}</span>
							</Link>
						</Button>
					)}
				</>
			}
			dangerZone={
				profile.anonymized_at || profile.role === "admin" ? undefined : (
					<AnonymizeDialog
						email={profile.email}
						name={profile.name || profile.email}
						upcomingCount={upcomingCount}
						onConfirm={(email) => anonymize.mutateAsync(email)}
						onDone={() => refetch()}
						trigger={
							<Button variant="danger-outline">
								<UserX size={16} aria-hidden="true" />
								<span>{t("anonymisoiHenkilo", "Anonymisoi henkilö")}</span>
							</Button>
						}
					/>
				)
			}
			technical={{
				id: profile.id,
				createdAt: profile.created_at,
				updatedAt: profile.updated_at,
			}}
		>
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t(
					"henkiloraporttiKuvaus",
					"Kaikki tähän käyttäjätiliin liitetyt tiedot. Lataa JSON-tiedosto vastaukseksi tietopyyntöön. Tarkista lisäksi hakusivun maininnat muualla.",
				)}
			</p>
			{outlookCount > 0 && (
				<Callout variant="info">
					{t(
						"outlookKopiot",
						"{{count}} varausta on tuotu Outlookista. Niistä on kopiot Outlook-kalentereissa, joita tämä sivu ei näytä.",
						{ count: outlookCount },
					)}
				</Callout>
			)}

			<Section title={t("kayttajanTiedot", "Tiedot")}>
				<dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
					<Field label={t("nimi", "Nimi")} value={profile.name} />
					<Field label={t("sahkoposti", "Sähköposti")} value={profile.email} />
					<Field
						label={t("rooli", "Rooli")}
						value={
							profile.role === "admin"
								? t("admin", "Ylläpitäjä")
								: t("kayttaja", "Käyttäjä")
						}
					/>
					<Field label={t("kieli", "Kieli")} value={language} />
					<Field
						label={t("ryhma", "Ryhmä")}
						value={profile.group_name}
						hideEmpty
					/>
					<Field
						label={t("tagit", "Tagit")}
						value={
							report.tags.length > 0 ? <Chips items={report.tags} /> : null
						}
					/>
					<Field
						label={t("moderoi", "Moderoi")}
						value={
							report.moderates.length > 0 ? (
								<Chips items={report.moderates} />
							) : null
						}
					/>
					<Field
						label={t("oletusyhteyshenkilo", "Oletusyhteyshenkilö")}
						value={[
							profile.default_contact_person,
							profile.default_contact_email,
							profile.default_contact_phone,
						]
							.filter(Boolean)
							.join(", ")}
					/>
					<Field
						label={t("profiiliTarkistettu", "Tiedot tarkistettu")}
						value={
							profile.profile_reviewed_at &&
							formatDateOnly(profile.profile_reviewed_at)
						}
					/>
				</dl>
			</Section>

			<Section
				title={t("varaukset", "Varaukset")}
				count={report.reservations.length}
			>
				{report.reservations.length === 0 ? (
					<Empty />
				) : (
					<ul className="divide-y divide-line-subtle">
						{report.reservations.map((r) => (
							<li key={r.id} className="py-2">
								<details>
									<summary className="focus-ring flex cursor-pointer flex-wrap items-center gap-x-3 gap-y-1 rounded-sm text-sm">
										<span className="font-semibold">{r.title}</span>
										<span className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
											{r.first_start && formatRange(r.first_start, r.last_end)}
											{r.occurrence_count > 1 &&
												` · ${t("kertaa", "{{count}} kertaa", { count: r.occurrence_count })}`}
										</span>
										<ReservationStatusChip
											status={r.status as ReservationStatus}
										/>
										{r.source === "outlook" && <OutlookBadge />}
										{r.deleted_at && (
											<StatusChip variant="neutral">
												{t("poistettuVaraus", "Poistettu")}
											</StatusChip>
										)}
									</summary>
									<dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 pl-4 text-sm">
										<Field
											label={t("resurssit", "Resurssit")}
											value={r.resources.join(", ")}
										/>
										{(
											[
												["description_rich", r.description_text],
												["description", r.description],
												["message_to_admins", r.message_to_admins],
												["admin_notes", r.admin_notes],
												["contact_person", r.contact_person],
												["contact_email", r.contact_email],
												["contact_phone", r.contact_phone],
												["cancel_reason", r.cancel_reason],
											] as const
										).map(([field, value]) => (
											<Field
												key={field}
												label={fieldLabel(t, field)}
												value={value}
												hideEmpty
											/>
										))}
									</dl>
									<Link
										to="/reservations/$id"
										params={{ id: r.id }}
										className="focus-ring mt-1 ml-4 inline-block rounded-sm text-xs text-accent underline-offset-2 hover:underline"
									>
										{t("avaaVaraus", "Avaa varaus")}
									</Link>
								</details>
							</li>
						))}
					</ul>
				)}
			</Section>

			<Section
				title={t(
					"yhteyshenkilonaMuualla",
					"Yhteyshenkilönä muiden varauksissa",
				)}
				count={report.contact_on_other_bookings.length}
			>
				{report.contact_on_other_bookings.length === 0 ? (
					<Empty />
				) : (
					<ul className="space-y-1 text-sm">
						{report.contact_on_other_bookings.map((r) => (
							<li key={r.id} className="flex flex-wrap gap-x-3">
								<Link
									to="/reservations/$id"
									params={{ id: r.id }}
									className="focus-ring rounded-sm font-semibold text-accent underline-offset-2 hover:underline"
								>
									{r.title}
								</Link>
								<span className="text-stone-600 dark:text-stone-400">
									{[r.contact_person, r.contact_email, r.contact_phone]
										.filter(Boolean)
										.join(", ")}
									{r.first_start && ` · ${formatDateOnly(r.first_start)}`}
								</span>
							</li>
						))}
					</ul>
				)}
			</Section>

			<Section
				title={t("palautteet", "Palautteet ja ilmoitukset")}
				count={
					report.feedback.length +
					report.surveys.length +
					report.bug_reports.length
				}
			>
				{report.feedback.length +
					report.surveys.length +
					report.bug_reports.length ===
				0 ? (
					<Empty />
				) : (
					<ul className="divide-y divide-line-subtle text-sm">
						{report.feedback.map((f) => (
							<TextsItem
								key={f.id}
								heading={`${t("varauspalaute", "Varauspalaute")} · ${formatDateOnly(f.start_time)}`}
								meta={
									f.answered_at
										? f.rating
											? t("arvosanaX", "Arvosana {{rating}}/5", {
													rating: f.rating,
												})
											: null
										: t("eiVastattu", "Ei vastattu")
								}
								texts={[
									["issue_description", f.issue_description],
									["damage_description", f.damage_description],
									["comments", f.comments],
									["admin_notes", f.admin_notes],
								]}
							/>
						))}
						{report.surveys.map((s) => (
							<TextsItem
								key={s.id}
								heading={`${t("kyselyvastaus", "Kyselyvastaus")} · ${formatDateOnly(s.created_at)}`}
								meta={
									s.rating
										? t("arvosanaX", "Arvosana {{rating}}/5", {
												rating: s.rating,
											})
										: null
								}
								texts={[
									["feedback", s.feedback],
									["suggestions", s.suggestions],
									["admin_notes", s.admin_notes],
								]}
							/>
						))}
						{report.bug_reports.map((b) => (
							<TextsItem
								key={b.id}
								heading={`${t("vikailmoitus", "Vikailmoitus")} · ${formatDateOnly(b.created_at)}`}
								meta={describeUserAgent(b.user_agent)}
								texts={[
									["message", b.message],
									["reply_email", b.reply_email],
									["admin_notes", b.admin_notes],
								]}
							/>
						))}
					</ul>
				)}
			</Section>

			<Section
				title={t("lahetetytSahkopostit", "Lähetetyt sähköpostit")}
				count={report.emails.total}
			>
				{report.emails.blocked_since && (
					<Callout variant="warning">
						{t(
							"osoiteEstettyRaportti",
							"Osoitteeseen ei lähetetä viestejä {{date}} alkaen, koska sitä ei ole olemassa.",
							{ date: formatDateOnly(report.emails.blocked_since) },
						)}
					</Callout>
				)}
				{report.emails.latest.length === 0 ? (
					<Empty />
				) : (
					<ul className="divide-y divide-line-subtle text-sm">
						{report.emails.latest.map((email) => (
							<li
								key={`${email.sent_at}-${email.recipient}-${email.kind}`}
								className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 py-2"
							>
								<span className="min-w-0">
									<span className="font-medium">
										{emailKindLabel(t, email.kind)}
									</span>
									<span className="text-stone-600 dark:text-stone-400">
										{" · "}
										{email.recipient}
										{" · "}
										{formatDateOnly(email.sent_at)}
									</span>
								</span>
								<EmailStatusChip status={email.status} />
							</li>
						))}
					</ul>
				)}
				{report.emails.total > report.emails.latest.length && (
					<p className="text-xs text-stone-600 dark:text-stone-400">
						{t("naytetaanUusimmat", "Näytetään uusimmat {{count}}.", {
							count: report.emails.latest.length,
						})}
					</p>
				)}
			</Section>

			<Section
				title={t("kirjautuminenJaIstunnot", "Kirjautuminen ja istunnot")}
			>
				<dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
					<Field
						label={t("kalenterilinkki", "Kalenterilinkki")}
						value={
							report.calendar_feed
								? t("kalenterilinkkiLuotu", "Luotu {{date}}", {
										date: formatDateOnly(report.calendar_feed.created_at),
									})
								: t("ei", "Ei")
						}
					/>
					<Field
						label={t("kirjautumiskoodit", "Kirjautumiskoodit")}
						value={t(
							"kirjautumiskooditMaara",
							"{{sent}} lähetetty, {{failed}} väärää yritystä",
							{
								sent: report.sign_in_codes.length,
								failed: report.failed_sign_in_codes.length,
							},
						)}
					/>
					<Field
						label={t("rajoituslaskurit", "Yrityslaskurit")}
						value={String(report.rate_limit_attempts.length)}
					/>
					<Field
						label={t("muistutukset", "Lähetetyt muistutukset")}
						value={String(report.reminders.length)}
					/>
					<Field
						label={t("luetutTiedotteet", "Luetut tiedotteet")}
						value={String(report.news_read_count)}
					/>
				</dl>
				{report.sessions.length > 0 && (
					<ul className="divide-y divide-line-subtle text-sm">
						{report.sessions.map((s) => (
							<li
								key={s.session_id}
								className="flex flex-wrap justify-between gap-x-3 py-2"
							>
								<span>
									{describeUserAgent(s.user_agent) ??
										t("tuntematon", "Tuntematon")}
									{s.ip && (
										<span className="text-stone-600 dark:text-stone-400">
											{" · "}
											{s.ip}
										</span>
									)}
									{s.impersonated && (
										<span className="text-stone-600 dark:text-stone-400">
											{" · "}
											{t("yllapitajaToimi", "ylläpitäjä toimi käyttäjänä")}
										</span>
									)}
								</span>
								<span className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
									{formatDate(s.session_started_at)}
									{s.revoked_at &&
										` · ${t("paatetty", "päätetty")} ${formatDateOnly(s.revoked_at)}`}
								</span>
							</li>
						))}
					</ul>
				)}
			</Section>

			<Section
				title={t("tapahtumaloki", "Tapahtumaloki")}
				count={report.audit.total}
				action={
					<Button variant="ghost" size="sm" asChild>
						<Link to="/admin/audit" search={{ person: profile.id }}>
							<ScrollText size={14} aria-hidden="true" />
							<span>{t("naytaKaikki", "Näytä kaikki")}</span>
						</Link>
					</Button>
				}
			>
				{report.audit.events.length === 0 ? (
					<Empty />
				) : (
					<AuditEventList events={report.audit.events} />
				)}
			</Section>
		</DetailLayout>
	);
}

function Section({
	title,
	count,
	action,
	children,
}: {
	title: string;
	count?: number;
	action?: ReactNode;
	children: ReactNode;
}) {
	return (
		<section className="space-y-3 rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
			<div className="flex items-center justify-between gap-2">
				<h2 className="text-lg font-semibold">
					{title}
					{count !== undefined && (
						<span className="text-sm font-normal tabular-nums text-stone-600 dark:text-stone-400">
							{" "}
							({count})
						</span>
					)}
				</h2>
				{action}
			</div>
			{children}
		</section>
	);
}

function Field({
	label,
	value,
	hideEmpty,
}: {
	label: string;
	value: ReactNode;
	hideEmpty?: boolean;
}) {
	const empty = value === null || value === undefined || value === "";
	if (empty && hideEmpty) return null;
	return (
		<>
			<dt className="text-stone-600 dark:text-stone-400">{label}</dt>
			<dd className="wrap-break-word whitespace-pre-line">
				{empty ? "–" : value}
			</dd>
		</>
	);
}

function Chips({ items }: { items: string[] }) {
	return (
		<span className="flex flex-wrap gap-1">
			{items.map((item) => (
				<Chip key={item}>{item}</Chip>
			))}
		</span>
	);
}

function Empty() {
	const { t } = useTranslation();
	return (
		<p className="text-sm text-stone-600 dark:text-stone-400">
			{t("eiTietoja", "Ei tietoja.")}
		</p>
	);
}

/** One feedback item with the texts it holds */
function TextsItem({
	heading,
	meta,
	texts,
}: {
	heading: string;
	meta: string | null;
	texts: [string, string | null | undefined][];
}) {
	const { t } = useTranslation();
	return (
		<li className="space-y-1 py-2">
			<p>
				<span className="font-semibold">{heading}</span>
				{meta && (
					<span className="text-stone-600 dark:text-stone-400"> · {meta}</span>
				)}
			</p>
			<dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 pl-4">
				{texts.map(([field, value]) => (
					<Field
						key={field}
						label={fieldLabel(t, field)}
						value={value}
						hideEmpty
					/>
				))}
			</dl>
		</li>
	);
}
