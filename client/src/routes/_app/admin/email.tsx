import { createFileRoute } from "@tanstack/react-router";
import { Loader2, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { BlockedAddressList } from "#/components/email/BlockedAddressList";
import { DeliveryTable } from "#/components/email/DeliveryTable";
import { EmailFailureList } from "#/components/email/EmailFailureList";
import { emailKindLabel } from "#/components/email/emailLabels";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { SegmentedControl } from "#/components/SegmentedControl";
import { Panel, StatCard } from "#/components/stats/StatsPanel";
import {
	useEmailBlocks,
	useEmailDelivery,
	useRemoveEmailBlock,
	useSyncEmailStatus,
} from "#/hooks/useEmailDelivery";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";
import { formatDeliveryTime, percentOf } from "#/utils/deliveryTime";

const PERIODS = ["7", "30", "90"] as const;
type Period = (typeof PERIODS)[number];

export const Route = createFileRoute("/_app/admin/email")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	validateSearch: (search: Record<string, unknown>): { days?: Period } => {
		const days = String(search.days ?? "");
		return PERIODS.includes(days as Period) ? { days: days as Period } : {};
	},
	component: EmailDeliveryPage,
});

function EmailDeliveryPage() {
	const { t, i18n } = useTranslation();
	const locale = i18n.resolvedLanguage ?? i18n.language;
	const { formatDateTime } = useDateFormatter();
	const navigate = Route.useNavigate();
	const period = Route.useSearch().days ?? "30";
	const { data, isLoading, isError } = useEmailDelivery(Number(period));
	const sync = useSyncEmailStatus();
	const blocks = useEmailBlocks();
	const removeBlock = useRemoveEmailBlock();

	const header = (
		<PageHeader
			title={t("sahkopostit", "Sähköpostit")}
			subtitle={t(
				"sahkopostitKuvaus",
				"Miten Kuutarin lähettämät sähköpostit ovat menneet perille. Tilat haetaan sähköpostipalvelusta kerran päivässä ja tällä painikkeella.",
			)}
			actions={
				<Button
					variant="outline"
					disabled={!data?.status_enabled || sync.isPending}
					onClick={() => sync.mutate()}
					className="gap-2"
				>
					{sync.isPending ? (
						<Loader2 className="animate-spin" size={16} />
					) : (
						<RefreshCw size={16} />
					)}
					<span>{t("paivitaTilat", "Päivitä tilat")}</span>
				</Button>
			}
		/>
	);

	if (isLoading) {
		return (
			<PageContainer width="wide">
				{header}
				<div className="flex items-center gap-2 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span>{t("ladataan", "Ladataan...")}</span>
				</div>
			</PageContainer>
		);
	}
	if (isError || !data) {
		return (
			<PageContainer width="wide">
				{header}
				<Callout variant="danger">
					{t(
						"toimitustilanHakuEpaonnistui",
						"Sähköpostien toimitustilan hakeminen epäonnistui.",
					)}
				</Callout>
			</PageContainer>
		);
	}

	const { totals } = data;
	const deliveredShare = percentOf(totals.delivered, totals.sent);
	const median = formatDeliveryTime(totals.median_seconds, locale);

	return (
		<PageContainer width="wide">
			{header}

			<div className="flex flex-wrap items-center justify-between gap-3">
				<SegmentedControl
					aria-label={t("ajanjakso", "Ajanjakso")}
					value={period}
					onChange={(days) => navigate({ search: { days }, replace: true })}
					options={[
						{ value: "7", label: t("paivaa7", "7 päivää") },
						{ value: "30", label: t("paivaa30", "30 päivää") },
						{ value: "90", label: t("paivaa90", "90 päivää") },
					]}
				/>
				{data.status_enabled && (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{data.synced_at
							? t("tilatPaivitetty", "Tilat päivitetty {{date}}", {
									date: formatDateTime(data.synced_at),
								})
							: t("tilojaEiVielaHaettu", "Tiloja ei ole vielä haettu")}
					</p>
				)}
			</div>

			{!data.status_enabled && (
				<Callout variant="info">
					{t(
						"toimitustilatEiKaytossa",
						"Toimitustiloja ei haeta, koska sähköpostipalvelun avainta (TEM_SECRET_KEY, TEM_PROJECT_ID) ei ole asetettu. Sivulla näkyy vain, mitä palvelu on ottanut vastaan.",
					)}
				</Callout>
			)}
			{data.sync_error && (
				<Callout variant="danger">
					{t(
						"tilojenHakuEpaonnistuiViimeksi",
						"Viimeisin tilojen haku epäonnistui: {{error}}",
						{
							error: data.sync_error,
						},
					)}
				</Callout>
			)}
			{sync.isError && <Callout variant="danger">{sync.error.message}</Callout>}
			{sync.data && (
				<output className="block text-sm text-stone-700 dark:text-stone-300">
					{t(
						"tilatHaettu",
						"Tarkistettiin {{checked}}: {{delivered}} perillä, {{failed}} epäonnistui.",
						sync.data,
					)}
				</output>
			)}

			<div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
				<StatCard label={t("lahetetty", "Lähetetty")} value={totals.sent} />
				<StatCard
					label={t("perilla", "Perillä")}
					value={deliveredShare == null ? "–" : `${deliveredShare} %`}
					hint={
						median
							? t("mediaaniaikaArvo", "Mediaaniaika {{time}}", { time: median })
							: undefined
					}
				/>
				<StatCard
					label={t("epaonnistui", "Epäonnistui")}
					value={totals.failed}
				/>
				<StatCard
					label={t("yli10min", "Yli 10 min")}
					value={totals.slow}
					hint={t("hitaatKuvaus", "Kirjautumiskoodi on voimassa 10 minuuttia")}
				/>
			</div>

			<Panel title={t("viestityypeittain", "Viestityypeittäin")}>
				{data.by_kind.length === 0 ? (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{t("eiLahetettyja", "Ei lähetettyjä sähköposteja.")}
					</p>
				) : (
					<DeliveryTable
						caption={t("viestityypeittain", "Viestityypeittäin")}
						firstColumn={t("viesti", "Viesti")}
						rows={data.by_kind.map(({ kind, ...counts }) => ({
							key: kind,
							label: emailKindLabel(t, kind),
							counts,
						}))}
					/>
				)}
			</Panel>

			<Panel
				title={t(
					"ongelmallisetVerkkotunnukset",
					"Ongelmalliset verkkotunnukset",
				)}
			>
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t(
						"ongelmallisetVerkkotunnuksetKuvaus",
						"Verkkotunnukset, joihin viestejä ei ole saatu perille tai joihin toimitus kestää tavallisesti yli 10 minuuttia.",
					)}
				</p>
				{data.problem_domains.length === 0 ? (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{t("eiOngelmia", "Ei ongelmia.")}
					</p>
				) : (
					<DeliveryTable
						caption={t(
							"ongelmallisetVerkkotunnukset",
							"Ongelmalliset verkkotunnukset",
						)}
						firstColumn={t("verkkotunnus", "Verkkotunnus")}
						rows={data.problem_domains.map(({ domain, ...counts }) => ({
							key: domain,
							label: domain,
							counts,
						}))}
					/>
				)}
			</Panel>

			<section className="space-y-3">
				<h2 className="text-lg font-semibold text-stone-900 dark:text-stone-100">
					{t("toimimattomatOsoitteet", "Toimimattomat osoitteet")}{" "}
					<span className="text-sm font-normal tabular-nums text-stone-600 dark:text-stone-400">
						({blocks.data?.length ?? 0})
					</span>
				</h2>
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t(
						"toimimattomatOsoitteetKuvaus",
						"Näihin osoitteisiin ei lähetetä viestejä, koska vastaanottava palvelin ilmoitti, ettei osoitetta ole. Kirjautumiskoodit lähetetään silti. Käyttäjää pyydetään korjaamaan tai vahvistamaan osoitteensa seuraavalla käynnillä, ja esto poistuu, kun viesti menee taas perille.",
					)}
				</p>
				{removeBlock.isError && (
					<Callout variant="danger">{removeBlock.error.message}</Callout>
				)}
				{blocks.isError ? (
					<Callout variant="danger">{blocks.error.message}</Callout>
				) : (blocks.data?.length ?? 0) === 0 ? (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{t("eiToimimattomiaOsoitteita", "Ei estettyjä osoitteita.")}
					</p>
				) : (
					<BlockedAddressList
						blocks={blocks.data ?? []}
						onRemove={(email) => removeBlock.mutate(email)}
						removing={removeBlock.isPending ? removeBlock.variables : undefined}
					/>
				)}
			</section>

			<section className="space-y-3">
				<h2 className="text-lg font-semibold text-stone-900 dark:text-stone-100">
					{t("epaonnistuneet", "Epäonnistuneet")}{" "}
					<span className="text-sm font-normal tabular-nums text-stone-600 dark:text-stone-400">
						({data.failures.length})
					</span>
				</h2>
				{data.failures.length === 0 ? (
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{t("eiEpaonnistuneita", "Ei epäonnistuneita viestejä.")}
					</p>
				) : (
					<EmailFailureList failures={data.failures} />
				)}
			</section>
		</PageContainer>
	);
}
