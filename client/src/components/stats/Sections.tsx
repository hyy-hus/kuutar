import { useTranslation } from "react-i18next";
import type { AdminStats, MyStats, UsageStats } from "#/hooks/useStats";
import { useDateFormatter } from "#/utils/date";
import {
	formatHours,
	formatPercent,
	formatWait,
	type StatsBucket,
} from "#/utils/statsUtils";
import {
	ApprovalTrendChart,
	BarList,
	BusyHoursHeatmap,
	ResourceUsageList,
	TrendChart,
} from "./Charts";
import { EmptyNote, Panel, SectionHeading, StatCard } from "./StatsPanel";

const GRID = "grid grid-cols-2 lg:grid-cols-4 gap-4";
const ROW = "grid grid-cols-1 lg:grid-cols-2 gap-4";

function NoData() {
	const { t } = useTranslation();
	return (
		<EmptyNote>
			{t("eiVarauksiaJaksolla", "Valitulla jaksolla ei ole varauksia.")}
		</EmptyNote>
	);
}

/** Usage of the selected resources: public ones for everyone, all of them for admins */
export function UsageSection({
	stats,
	bucket,
	includesPrivate,
	newUsers,
}: {
	stats: UsageStats;
	bucket: StatsBucket;
	includesPrivate: boolean;
	/** Users who signed up in the period (admins only) */
	newUsers?: number;
}) {
	const { t, i18n } = useTranslation();
	const { totals } = stats;
	const empty = totals.occurrences === 0;

	return (
		<div className="space-y-4">
			<div className="space-y-1">
				<SectionHeading>{t("kaytto", "Käyttö")}</SectionHeading>
				<p className="text-xs text-stone-600 dark:text-stone-400">
					{includesPrivate
						? t(
								"kayttoKaikkiResurssitOhje",
								"Vahvistetut varaukset kaikilla valituilla resursseilla, myös yksityisillä.",
							)
						: t(
								"kayttoJulkisetResurssitOhje",
								"Vahvistetut varaukset valituilla julkisilla resursseilla.",
							)}
				</p>
			</div>
			<div className={GRID}>
				<StatCard
					label={t("varaukset", "Varaukset")}
					value={totals.occurrences}
				/>
				<StatCard
					label={t("varatutTunnit", "Varatut tunnit")}
					value={formatHours(totals.hours, i18n.language)}
					hint={t(
						"resurssejaKaytossaNM",
						"{{used}} / {{total}} resurssia käytössä",
						{
							used: totals.resources_used,
							total: totals.resources_in_scope,
						},
					)}
				/>
				<StatCard
					label={t("kayttoaste", "Käyttöaste")}
					value={formatPercent(totals.occupancy ?? 0, i18n.language)}
					hint={t(
						"kayttoasteOhje",
						"varatut tunnit kaikista vuorokauden tunneista",
					)}
				/>
				<StatCard
					label={t("varaajia", "Varaajia")}
					value={totals.bookers}
					hint={
						newUsers !== undefined
							? t("uusiaKayttajiaN", "{{count}} uutta käyttäjää", {
									count: newUsers,
								})
							: undefined
					}
				/>
			</div>

			<div className={ROW}>
				<Panel title={t("varauksetAjanjaksolla", "Varaukset ajan mittaan")}>
					{empty ? (
						<NoData />
					) : (
						<TrendChart
							data={stats.trend}
							bucket={bucket}
							label={t("varauksetAjanjaksolla", "Varaukset ajan mittaan")}
						/>
					)}
				</Panel>
				<Panel title={t("resurssienKaytto", "Resurssien käyttö")}>
					{stats.resources.length ? (
						<ResourceUsageList data={stats.resources} />
					) : (
						<NoData />
					)}
				</Panel>
			</div>

			<Panel title={t("ruuhkaAjat", "Ruuhka-ajat")}>
				{empty ? <NoData /> : <BusyHoursHeatmap cells={stats.busy_hours} />}
			</Panel>
		</div>
	);
}

export function MySection({
	stats,
	bucket,
}: {
	stats: MyStats;
	bucket: StatsBucket;
}) {
	const { t, i18n } = useTranslation();

	return (
		<div className="space-y-4">
			<SectionHeading>{t("omatTilastot", "Omat tilastot")}</SectionHeading>
			<div className={GRID}>
				<StatCard
					label={t("omatVaraukset", "Omat varaukset")}
					value={stats.totals.occurrences}
				/>
				<StatCard
					label={t("varatutTunnit", "Varatut tunnit")}
					value={formatHours(stats.totals.hours, i18n.language)}
				/>
				<StatCard
					label={t("odottavatNyt", "Odottavat nyt")}
					value={stats.pending_now}
				/>
				<StatCard
					label={t("peruutetut", "Peruutetut")}
					value={stats.cancelled}
				/>
			</div>

			<div className={ROW}>
				<Panel
					title={t("omatVarauksetAjanjaksolla", "Omat varaukset ajan mittaan")}
				>
					{stats.totals.occurrences ? (
						<TrendChart
							data={stats.trend}
							bucket={bucket}
							label={t(
								"omatVarauksetAjanjaksolla",
								"Omat varaukset ajan mittaan",
							)}
						/>
					) : (
						<NoData />
					)}
				</Panel>
				<Panel title={t("omatSuosikit", "Omat suosikkiresurssit")}>
					{stats.favourite_resources.length ? (
						<ResourceUsageList
							data={stats.favourite_resources}
							showOccupancy={false}
						/>
					) : (
						<NoData />
					)}
				</Panel>
			</div>
		</div>
	);
}

export function AdminSection({
	stats,
	bucket,
	from,
}: {
	stats: AdminStats;
	bucket: StatsBucket;
	/** Start of the period, ISO */
	from: string;
}) {
	const { t, i18n } = useTranslation();
	const { formatDate } = useDateFormatter();
	const { approvals, cancellations, lead_time } = stats;
	const decided = approvals.approved + approvals.rejected;
	const historyStartsLater =
		!approvals.history_since ||
		new Date(approvals.history_since) > new Date(from);
	const count = (n: number) => `${n} ${t("kpl", "kpl")}`;

	return (
		<div className="space-y-4">
			<SectionHeading>{t("yllpito", "Ylläpito")}</SectionHeading>
			<div className={GRID}>
				<StatCard
					label={t("odottavatNyt", "Odottavat nyt")}
					value={stats.pending_now}
					hint={
						stats.oldest_pending_hours != null
							? t("vanhinOdottanut", "vanhin odottanut {{time}}", {
									time: formatWait(stats.oldest_pending_hours, i18n.language),
								})
							: undefined
					}
				/>
				<StatCard
					label={t("hyvaksymisaika", "Hyväksymisaika")}
					value={
						approvals.median_hours != null
							? formatWait(approvals.median_hours, i18n.language)
							: "–"
					}
					hint={
						approvals.p90_hours != null
							? t("hyvaksymisaikaP90", "mediaani · 90 % alle {{time}}", {
									time: formatWait(approvals.p90_hours, i18n.language),
								})
							: t("mediaani", "Mediaani")
					}
				/>
				<StatCard
					label={t("hyvaksytyt", "Hyväksytyt")}
					value={
						decided
							? formatPercent(approvals.approved / decided, i18n.language)
							: "–"
					}
					hint={t("paatoksiaN", "{{count}} päätöstä", { count: decided })}
				/>
				<StatCard
					label={t("peruutusaste", "Peruutusaste")}
					value={
						cancellations.reservations
							? formatPercent(
									cancellations.cancelled / cancellations.reservations,
									i18n.language,
								)
							: "–"
					}
					hint={t(
						"myohaisiaPeruutuksiaN",
						"joista {{count}} alle vuorokautta ennen alkua",
						{
							count: cancellations.late,
						},
					)}
				/>
			</div>

			{historyStartsLater && (
				<p className="text-xs text-stone-600 dark:text-stone-400">
					{approvals.history_since
						? t(
								"hyvaksymishistoriaAlkaen",
								"Hyväksymisajat on tallennettu {{date}} alkaen.",
								{ date: formatDate(approvals.history_since) },
							)
						: t(
								"hyvaksymishistoriaPuuttuu",
								"Hyväksymisaikoja ei ole vielä tallennettu.",
							)}
				</p>
			)}

			<div className={ROW}>
				<Panel
					title={t("hyvaksymisenMediaaniaika", "Hyväksymisen mediaaniaika")}
				>
					{approvals.approved ? (
						<ApprovalTrendChart data={approvals.trend} bucket={bucket} />
					) : (
						<EmptyNote>
							{t("eiHyvaksyntojaJaksolla", "Jaksolla ei hyväksytty pyyntöjä.")}
						</EmptyNote>
					)}
				</Panel>
				<Panel title={t("pyyntojenKasittely", "Pyyntöjen käsittely")}>
					<p className="text-xs text-stone-600 dark:text-stone-400">
						{t(
							"pyyntojenKasittelyOhje",
							"Jaksolla tehdyt päätökset. Kierroshakemukset eivät ole mukana.",
						)}
					</p>
					<BarList
						rows={[
							{
								key: "approved",
								label: t("hyvaksytyt", "Hyväksytyt"),
								value: approvals.approved,
								detail: count(approvals.approved),
							},
							{
								key: "rejected",
								label: t("hylatyt", "Hylätyt"),
								value: approvals.rejected,
								detail: count(approvals.rejected),
							},
							{
								key: "withdrawn",
								label: t("varaajanPeruttamat", "Varaajan peruttamat"),
								value: approvals.withdrawn,
								detail: count(approvals.withdrawn),
							},
							{
								key: "instant",
								label: t("vahvistettuHeti", "Vahvistettu heti"),
								value: approvals.confirmed_on_creation,
								detail: count(approvals.confirmed_on_creation),
							},
						]}
					/>
				</Panel>
			</div>

			<div className={ROW}>
				<Panel
					title={t("varausajankohdanEnnakointi", "Kuinka ajoissa varataan")}
				>
					<BarList
						rows={[
							{
								key: "same_day",
								label: t("alleVuorokausi", "Alle vuorokausi"),
								value: lead_time.same_day,
								detail: count(lead_time.same_day),
							},
							{
								key: "week",
								label: t("vuorokaudestaViikkoon", "1–7 päivää"),
								value: lead_time.week,
								detail: count(lead_time.week),
							},
							{
								key: "month",
								label: t("viikostaKuukauteen", "1–4 viikkoa"),
								value: lead_time.month,
								detail: count(lead_time.month),
							},
							{
								key: "longer",
								label: t("yliKuukausi", "Yli 4 viikkoa"),
								value: lead_time.longer,
								detail: count(lead_time.longer),
							},
						]}
					/>
				</Panel>
				<Panel title={t("aktiivisimmatKyttjt", "Aktiivisimmat käyttäjät")}>
					{stats.top_users.length ? (
						<BarList
							rows={stats.top_users.map((u) => ({
								key: u.user_id,
								label: u.email,
								value: u.hours,
								detail: `${count(u.count)} · ${formatHours(u.hours, i18n.language)} h`,
							}))}
						/>
					) : (
						<NoData />
					)}
				</Panel>
			</div>

			<Panel title={t("ryhmienKaytto", "Ryhmien käyttö")}>
				<p className="text-xs text-stone-600 dark:text-stone-400">
					{t(
						"ryhmienKayttoOhje",
						"Usean ryhmän jäsenen varaukset lasketaan jokaiselle hänen ryhmälleen, joten ryhmien summa voi olla kokonaismäärää suurempi.",
					)}
				</p>
				{stats.groups.length ? (
					<BarList
						rows={stats.groups.map((g) => ({
							key: g.group_id,
							label: g.group_name,
							value: g.hours,
							detail: `${count(g.count)} · ${formatHours(g.hours, i18n.language)} h`,
						}))}
					/>
				) : (
					<NoData />
				)}
			</Panel>
		</div>
	);
}
