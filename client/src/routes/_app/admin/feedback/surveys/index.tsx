import { createFileRoute } from "@tanstack/react-router";
import { Loader2, MessageSquareText, Search, Star } from "lucide-react";
import { useDeferredValue, useEffect, useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { EmptyState } from "#/components/EmptyState";
import { FeedbackStatusChip } from "#/components/FeedbackStatusChip";
import { FeedbackTabs } from "#/components/FeedbackTabs";
import { FilterBar } from "#/components/FilterBar";
import { Input } from "#/components/Input";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { SegmentedControl } from "#/components/SegmentedControl";
import { StatusChip } from "#/components/StatusChip";
import { BarList } from "#/components/stats/Charts";
import { Panel, StatCard } from "#/components/stats/StatsPanel";
import {
	type HandledFilter,
	type SurveyResponse,
	useFeedbackSettings,
	useSurveyResponses,
	useSurveySummary,
	useUpdateFeedbackSettings,
	useUpdateSurveyResponse,
} from "#/hooks/useFeedback";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";

export const Route = createFileRoute("/_app/admin/feedback/surveys/")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: SurveyPage,
});

const PAGE_SIZE = 50;
type Period = "90" | "365";

/** Midnight `days` days ago, as ISO; stable within a day so the query key is too */
function daysAgo(days: number): string {
	const d = new Date();
	d.setHours(0, 0, 0, 0);
	d.setDate(d.getDate() - days);
	return d.toISOString();
}

function SurveyPage() {
	const { t } = useTranslation();
	return (
		<PageContainer width="wide">
			<PageHeader
				title={t("tyytyvaisyyskysely", "Tyytyväisyyskysely")}
				subtitle={t(
					"tyytyvaisyyskyselyKuvaus",
					"Käyttäjät saavat etusivulle kyselyn, jossa pyydetään arvosanaa 1–5 ja vapaata palautetta.",
				)}
			/>
			<FeedbackTabs />
			<SurveySettings />
			<Summary />
			<Answers />
		</PageContainer>
	);
}

function Summary() {
	const { t, i18n } = useTranslation();
	const [period, setPeriod] = useState<Period>("90");
	const from = useMemo(() => daysAgo(Number(period)), [period]);
	const { data, isLoading, isError } = useSurveySummary(from);
	const number = new Intl.NumberFormat(i18n.language, {
		maximumFractionDigits: 1,
		minimumFractionDigits: 1,
	});

	return (
		<section className="space-y-3">
			<div className="flex flex-wrap items-center justify-between gap-2">
				<h2 className="text-lg font-semibold">{t("arvosanat", "Arvosanat")}</h2>
				<SegmentedControl<Period>
					aria-label={t("ajanjakso", "Ajanjakso")}
					value={period}
					onChange={setPeriod}
					options={[
						{ value: "90", label: t("kolmeKuukautta", "3 kk") },
						{ value: "365", label: t("kaksitoistaKuukautta", "12 kk") },
					]}
				/>
			</div>
			{isLoading ? (
				<Loader2 className="animate-spin text-stone-500" size={18} />
			) : isError || !data ? (
				<Callout variant="danger">
					{t("palautteenHakuEpaonnistui", "Palautteen hakeminen epäonnistui.")}
				</Callout>
			) : (
				<div className="grid grid-cols-1 gap-3 md:grid-cols-3">
					<div className="grid grid-cols-2 gap-3 md:col-span-1 md:grid-cols-1">
						<StatCard
							label={t("keskiarvo", "Keskiarvo")}
							value={data.average == null ? "–" : number.format(data.average)}
							hint={t("asteikko15", "asteikolla 1–5")}
						/>
						<StatCard
							label={t("vastauksia", "Vastauksia")}
							value={data.answered}
							hint={t("ohitettiinCount", "{{count}} ohitti kyselyn", {
								count: data.dismissed,
							})}
						/>
					</div>
					<Panel
						title={t("arvosanojenJakauma", "Arvosanojen jakauma")}
						className="md:col-span-2"
					>
						<BarList
							rows={[5, 4, 3, 2, 1].map((rating) => {
								const count = data.distribution[rating - 1] ?? 0;
								const share = data.answered
									? Math.round((count / data.answered) * 100)
									: 0;
								return {
									key: String(rating),
									label: String(rating),
									value: count,
									detail: `${count} · ${share} %`,
									muted: count === 0,
								};
							})}
						/>
					</Panel>
				</div>
			)}
		</section>
	);
}

/** When every user has had their first prompt: the start plus the spread */
function spreadEnd(startedAt: string, spreadDays: number): Date {
	return new Date(new Date(startedAt).getTime() + spreadDays * 86_400_000);
}

function SurveySettings() {
	const { t } = useTranslation();
	const { formatDateOnly } = useDateFormatter();
	const { data: settings } = useFeedbackSettings();
	const save = useUpdateFeedbackSettings();
	const [enabled, setEnabled] = useState(false);
	const [spread, setSpread] = useState("");
	const [cooldown, setCooldown] = useState("");
	const ids = {
		enabled: useId(),
		spread: useId(),
		cooldown: useId(),
	};

	useEffect(() => {
		if (settings) {
			setEnabled(settings.survey_enabled);
			setSpread(String(settings.survey_spread_days));
			setCooldown(String(settings.survey_cooldown_days));
		}
	}, [settings]);

	if (!settings) return null;
	const spreadDays = Number(spread);
	const days = Number(cooldown);
	const valid =
		spread !== "" &&
		Number.isInteger(spreadDays) &&
		spreadDays >= 0 &&
		spreadDays <= 365 &&
		Number.isInteger(days) &&
		days >= 1 &&
		days <= 730;
	const changed =
		enabled !== settings.survey_enabled ||
		spreadDays !== settings.survey_spread_days ||
		days !== settings.survey_cooldown_days;
	const end =
		settings.survey_enabled && settings.survey_started_at
			? spreadEnd(settings.survey_started_at, settings.survey_spread_days)
			: null;

	return (
		<details className="group rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
			<summary className="focus-ring flex cursor-pointer select-none flex-wrap items-center gap-2 text-sm font-medium">
				{t("kyselynAsetukset", "Kyselyn asetukset")}
				{settings.survey_enabled ? (
					<StatusChip variant="success">{t("kaytossa", "Käytössä")}</StatusChip>
				) : (
					<StatusChip variant="neutral">
						{t("poisPaalta", "Pois päältä")}
					</StatusChip>
				)}
				{end && end > new Date() && (
					<span className="text-xs font-normal text-stone-600 dark:text-stone-400">
						{t(
							"kaikkiaKysytaanViimeistaan",
							"Kaikilta on kysytty viimeistään {{date}}",
							{ date: formatDateOnly(end) },
						)}
					</span>
				)}
			</summary>
			<form
				className="mt-4 space-y-4"
				onSubmit={(e) => {
					e.preventDefault();
					if (valid) {
						save.mutate({
							survey_enabled: enabled,
							survey_spread_days: spreadDays,
							survey_cooldown_days: days,
						});
					}
				}}
			>
				<label
					htmlFor={ids.enabled}
					className="flex items-start gap-2 text-sm font-medium"
				>
					<input
						id={ids.enabled}
						type="checkbox"
						checked={enabled}
						onChange={(e) => setEnabled(e.target.checked)}
						className="mt-0.5 h-4 w-4 cursor-pointer accent-purple-600"
					/>
					<span>
						{t("kyselyKaytossa", "Kysy käyttäjiltä")}
						<span className="block text-xs font-normal text-stone-600 dark:text-stone-400">
							{t(
								"kyselyKaytossaOhje",
								"Kysely näytetään kaikille, joilla on ollut varaus, kullekin omana satunnaisena ajankohtanaan.",
							)}
						</span>
					</span>
				</label>
				<div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
					<div className="space-y-1">
						<label htmlFor={ids.spread} className="text-sm font-medium">
							{t("kyselyHajautus", "Ensimmäiset kyselyt jaetaan (päivää)")}
						</label>
						<Input
							id={ids.spread}
							type="number"
							min={0}
							max={365}
							step={1}
							value={spread}
							onChange={(e) => setSpread(e.target.value)}
						/>
						<p className="text-xs text-stone-600 dark:text-stone-400">
							{t(
								"kyselyHajautusOhje",
								"Jokaiselle käyttäjälle arvotaan oma hetki tältä ajalta käyttöönotosta lukien. 0 = kaikille heti.",
							)}
						</p>
					</div>
					<div className="space-y-1">
						<label htmlFor={ids.cooldown} className="text-sm font-medium">
							{t("kysyntavali", "Väli samalle käyttäjälle (päivää)")}
						</label>
						<Input
							id={ids.cooldown}
							type="number"
							min={1}
							max={730}
							step={1}
							value={cooldown}
							onChange={(e) => setCooldown(e.target.value)}
						/>
						<p className="text-xs text-stone-600 dark:text-stone-400">
							{t(
								"kysyntavaliOhje",
								"Laskettu vastauksesta tai kyselyn sulkemisesta.",
							)}
						</p>
					</div>
				</div>
				{!valid && (
					<p className="text-xs text-red-600 dark:text-red-400">
						{t(
							"kyselyAsetuksetVirhe",
							"Jakson pitää olla 0–365 ja välin 1–730 päivää.",
						)}
					</p>
				)}
				{save.isError && (
					<p role="alert" className="text-xs text-red-600 dark:text-red-400">
						{save.error.message}
					</p>
				)}
				<div className="flex items-center gap-3">
					<Button type="submit" disabled={!valid || !changed || save.isPending}>
						{save.isPending && <Loader2 className="animate-spin" size={16} />}
						{t("tallenna", "Tallenna")}
					</Button>
					{save.isSuccess && !changed && (
						<output className="text-sm text-stone-600 dark:text-stone-400">
							{t("tallennettu", "Tallennettu.")}
						</output>
					)}
				</div>
			</form>
		</details>
	);
}

function Answers() {
	const { t } = useTranslation();
	const [status, setStatus] = useState<HandledFilter>("open");
	const [hasText, setHasText] = useState(true);
	const [query, setQuery] = useState("");
	const [limit, setLimit] = useState(PAGE_SIZE);
	const q = useDeferredValue(query.trim());
	const { data, isLoading, isError, isFetching } = useSurveyResponses({
		status,
		hasText,
		q,
		limit,
	});

	return (
		<section className="space-y-3">
			<h2 className="text-lg font-semibold">{t("vastaukset", "Vastaukset")}</h2>
			<FilterBar>
				<SegmentedControl<HandledFilter>
					aria-label={t("tila", "Tila")}
					value={status}
					onChange={(value) => {
						setStatus(value);
						setLimit(PAGE_SIZE);
					}}
					options={[
						{ value: "open", label: t("lukemattomat", "Lukemattomat") },
						{ value: "handled", label: t("luetut", "Luetut") },
						{ value: "all", label: t("kaikki", "Kaikki") },
					]}
				/>
				<label className="flex items-center gap-2 text-sm">
					<input
						type="checkbox"
						checked={hasText}
						onChange={(e) => {
							setHasText(e.target.checked);
							setLimit(PAGE_SIZE);
						}}
						className="h-4 w-4 cursor-pointer accent-purple-600"
					/>
					{t("vainKirjoitetut", "Vain kirjoitetut")}
				</label>
				<div className="relative w-full max-w-sm">
					<Search
						size={14}
						aria-hidden="true"
						className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-stone-600 dark:text-stone-400"
					/>
					<Input
						type="search"
						size="sm"
						value={query}
						onChange={(e) => {
							setQuery(e.target.value);
							setLimit(PAGE_SIZE);
						}}
						aria-label={t("haeVastauksia", "Hae vastauksia")}
						placeholder={t(
							"haeIlmoituksiaPlaceholder",
							"Hae tekstillä, nimellä tai sähköpostilla",
						)}
						className="pl-8"
					/>
				</div>
			</FilterBar>

			{isLoading ? (
				<Loader2 className="animate-spin text-stone-500" size={18} />
			) : isError || !data ? (
				<Callout variant="danger">
					{t("palautteenHakuEpaonnistui", "Palautteen hakeminen epäonnistui.")}
				</Callout>
			) : data.items.length === 0 ? (
				<EmptyState
					icon={MessageSquareText}
					title={
						q
							? t("eiHakutuloksia", "Ei hakutuloksia")
							: t("eiVastauksia", "Ei vastauksia")
					}
				/>
			) : (
				<>
					<ul className="divide-y divide-stone-200 overflow-hidden rounded-md border-2 border-stone-800 bg-stone-50 dark:divide-stone-800 dark:border-stone-300 dark:bg-stone-900">
						{data.items.map((item) => (
							<AnswerRow key={item.id} item={item} />
						))}
					</ul>
					{data.items.length < data.total && (
						<div className="flex justify-center">
							<Button
								variant="outline"
								disabled={isFetching}
								onClick={() => setLimit((l) => l + PAGE_SIZE)}
							>
								{isFetching && <Loader2 className="animate-spin" size={16} />}
								{t("naytaLisaa", "Näytä lisää")}
							</Button>
						</div>
					)}
				</>
			)}
		</section>
	);
}

function AnswerRow({ item }: { item: SurveyResponse }) {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const update = useUpdateSurveyResponse();
	const read = Boolean(item.handled_at);
	const hasText = Boolean(item.feedback || item.suggestions);

	return (
		<li className="space-y-2 px-4 py-3">
			<div className="flex flex-wrap items-center gap-x-3 gap-y-1">
				<StatusChip
					variant={
						item.rating >= 4
							? "success"
							: item.rating === 3
								? "neutral"
								: "warning"
					}
					icon={Star}
				>
					{t("arvosanaN", "Arvosana {{rating}}", { rating: item.rating })}
				</StatusChip>
				<span className="text-xs text-stone-600 dark:text-stone-400">
					{formatDateTime(item.created_at)} ·{" "}
					{item.user_name ||
						item.user_email ||
						t("poistettuKayttaja", "Poistettu käyttäjä")}
				</span>
				{hasText && (
					<span className="ml-auto flex items-center gap-2">
						<FeedbackStatusChip handled={read} />
						<Button
							variant="outline"
							size="sm"
							disabled={update.isPending}
							onClick={() =>
								update.mutate({ id: item.id, update: { handled: !read } })
							}
						>
							{read
								? t("merkitseLukemattomaksi", "Merkitse lukemattomaksi")
								: t("merkitseLuetuksi", "Merkitse luetuksi")}
						</Button>
					</span>
				)}
			</div>
			{item.feedback && (
				<div className="text-sm">
					<p className="text-xs font-medium text-stone-600 dark:text-stone-400">
						{t("palaute", "Palaute")}
					</p>
					<p className="whitespace-pre-wrap break-words">{item.feedback}</p>
				</div>
			)}
			{item.suggestions && (
				<div className="text-sm">
					<p className="text-xs font-medium text-stone-600 dark:text-stone-400">
						{t("toiveet", "Toiveet")}
					</p>
					<p className="whitespace-pre-wrap break-words">{item.suggestions}</p>
				</div>
			)}
		</li>
	);
}
