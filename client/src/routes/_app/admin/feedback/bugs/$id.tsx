import { createFileRoute } from "@tanstack/react-router";
import { Loader2, Mail, UserRoundCog } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { BackLink } from "#/components/BackLink";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { DetailLayout } from "#/components/DetailLayout";
import { FeedbackStatusChip } from "#/components/FeedbackStatusChip";
import { HandledControls } from "#/components/HandledControls";
import { useBugReport, useUpdateBugReport } from "#/hooks/useFeedback";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";
import type { ErrorEntry } from "#/utils/errorLog";
import { describeUserAgent } from "#/utils/userAgent";

export const Route = createFileRoute("/_app/admin/feedback/bugs/$id")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: BugReportPage,
});

/** A context value as text, or null when it is missing or not a primitive */
function text(value: unknown): string | null {
	if (typeof value === "string") return value || null;
	if (typeof value === "number" || typeof value === "boolean") {
		return String(value);
	}
	return null;
}

function errorsOf(value: unknown): ErrorEntry[] {
	return Array.isArray(value)
		? value.filter(
				(e): e is ErrorEntry =>
					typeof e === "object" && e !== null && "kind" in e && "at" in e,
			)
		: [];
}

function Section({ title, children }: { title: string; children: ReactNode }) {
	return (
		<section className="space-y-2">
			<h2 className="text-lg font-semibold">{title}</h2>
			{children}
		</section>
	);
}

function BugReportPage() {
	const { t } = useTranslation();
	const { id } = Route.useParams();
	const { formatDateTime, formatTime } = useDateFormatter();
	const { data: report, isLoading, isError } = useBugReport(id);
	const update = useUpdateBugReport(id);

	if (isLoading) {
		return (
			<div className="flex items-center gap-2 py-8 text-stone-600 dark:text-stone-400">
				<Loader2 className="animate-spin" size={18} />
				<span>{t("ladataan", "Ladataan...")}</span>
			</div>
		);
	}
	if (isError || !report) {
		return (
			<Callout variant="danger">
				{t("ilmoitustaEiLoytynyt", "Ilmoitusta ei löytynyt.")}
			</Callout>
		);
	}

	const ctx = report.context;
	const sender = report.user_id
		? report.user_name ||
			report.user_email ||
			t("poistettuKayttaja", "Poistettu käyttäjä")
		: t("vieras", "Vieras");
	const versions = [
		text(ctx.clientVersion),
		text(ctx.clientCommit),
		text(ctx.serverVersion),
	].filter(Boolean);
	const rows: [string, ReactNode][] = [
		[
			t("lahettaja", "Lähettäjä"),
			report.user_email && report.user_name
				? `${report.user_name} (${report.user_email})`
				: sender,
		],
		[
			t("sivu", "Sivu"),
			text(ctx.href) && <code className="break-all">{text(ctx.href)}</code>,
		],
		[
			t("edellinenSivu", "Edellinen sivu"),
			text(ctx.previousHref) && (
				<code className="break-all">{text(ctx.previousHref)}</code>
			),
		],
		[
			t("selain", "Selain"),
			describeUserAgent(report.user_agent) ?? report.user_agent,
		],
		[t("kieli", "Kieli"), text(ctx.locale)],
		[t("teema", "Teema"), text(ctx.theme)],
		[t("naytonKoko", "Näytön koko"), text(ctx.viewport)],
		[t("versio", "Versio"), versions.length ? versions.join(" / ") : null],
		[
			t("verkkoyhteys", "Verkkoyhteys"),
			ctx.online === false ? t("eiYhteytta", "Ei yhteyttä") : null,
		],
	];
	const errors = errorsOf(ctx.recentErrors);

	return (
		<DetailLayout
			back={
				<BackLink to="/admin/feedback/bugs">
					{t("takaisinVirheilmoituksiin", "Takaisin virheilmoituksiin")}
				</BackLink>
			}
			title={t("virheilmoitus", "Virheilmoitus")}
			subtitle={formatDateTime(report.created_at)}
			status={<FeedbackStatusChip handled={Boolean(report.handled_at)} />}
			actions={
				report.wants_reply &&
				report.reply_email && (
					<Button asChild>
						<a href={`mailto:${report.reply_email}`}>
							<Mail size={16} />
							<span>{t("vastaaSahkopostilla", "Vastaa sähköpostilla")}</span>
						</a>
					</Button>
				)
			}
			technical={{ id: report.id, createdAt: report.created_at }}
		>
			<Section title={t("viesti", "Viesti")}>
				<p className="whitespace-pre-wrap break-words rounded-md border border-stone-300 bg-stone-50 p-4 text-sm dark:border-stone-700 dark:bg-stone-900">
					{report.message}
				</p>
				{report.wants_reply && report.reply_email && (
					<p className="text-sm text-stone-700 dark:text-stone-300">
						{t(
							"toivooVastaustaOsoitteeseen",
							"Toivoo vastausta osoitteeseen {{email}}.",
							{
								email: report.reply_email,
							},
						)}
					</p>
				)}
				{report.impersonator_id && (
					<Callout variant="info" icon={UserRoundCog}>
						{t(
							"lahetettyKayttajanaToimiessa",
							"Lähetetty, kun {{admin}} toimi käyttäjänä.",
							{
								admin:
									report.impersonator_name || t("yllapitaja", "ylläpitäjä"),
							},
						)}
					</Callout>
				)}
			</Section>

			<Section title={t("tilanne", "Tilanne lähetyshetkellä")}>
				<dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
					{rows
						.filter(([, value]) => value)
						.map(([label, value]) => (
							<div key={label} className="contents">
								<dt className="text-stone-600 dark:text-stone-400">{label}</dt>
								<dd className="min-w-0">{value}</dd>
							</div>
						))}
				</dl>
			</Section>

			<Section title={t("viimeaikaisetVirheet", "Viimeaikaiset virheet")}>
				{errors.length === 0 ? (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{t("eiVirheita", "Selain ei ollut kohdannut virheitä.")}
					</p>
				) : (
					<ul className="divide-y divide-stone-200 rounded-md border border-stone-300 bg-stone-50 text-sm dark:divide-stone-800 dark:border-stone-700 dark:bg-stone-900">
						{errors.map((e) => (
							<li
								key={`${e.at}-${e.kind}-${e.kind === "api" ? e.path : e.message}`}
								className="space-y-1 px-4 py-2"
							>
								<p className="flex flex-wrap gap-x-3">
									<span className="font-mono text-xs text-stone-600 dark:text-stone-400">
										{formatTime(e.at)}
									</span>
									{e.kind === "api" ? (
										<code className="break-all">
											{e.method} {e.path} →{" "}
											{e.status === 0
												? t("verkkovirhe", "verkkovirhe")
												: e.status}
										</code>
									) : (
										<span className="break-words">{e.message}</span>
									)}
								</p>
								{e.kind === "script" && e.stack && (
									<pre className="overflow-x-auto text-xs text-stone-600 dark:text-stone-400">
										{e.stack}
									</pre>
								)}
							</li>
						))}
					</ul>
				)}
			</Section>

			<HandledControls
				key={`${report.handled_at}-${report.admin_notes}`}
				handledAt={report.handled_at}
				handledByName={report.handled_by_name}
				adminNotes={report.admin_notes}
				pending={update.isPending}
				error={update.isError ? update.error.message : null}
				onChange={(change) => update.mutate(change)}
			/>
		</DetailLayout>
	);
}
