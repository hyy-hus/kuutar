import { createFileRoute, Link } from "@tanstack/react-router";
import { ExternalLink, Loader2, MessageSquareText, Search } from "lucide-react";
import { useDeferredValue, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { BookingFeedbackAnswer } from "#/components/BookingFeedbackAnswer";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { EmptyState } from "#/components/EmptyState";
import { FeedbackStatusChip } from "#/components/FeedbackStatusChip";
import { FeedbackTabs } from "#/components/FeedbackTabs";
import { FilterBar } from "#/components/FilterBar";
import { HandledControls } from "#/components/HandledControls";
import { Input } from "#/components/Input";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { SegmentedControl } from "#/components/SegmentedControl";
import { StatusChip } from "#/components/StatusChip";
import { BarList } from "#/components/stats/Charts";
import { Panel } from "#/components/stats/StatsPanel";
import { useIsAdmin } from "#/hooks/useAuth";
import {
	type HandledFilter,
	type ReservationFeedback,
	useBookingFeedback,
	useBookingFeedbackSummary,
	useFeedbackSettings,
	useUpdateBookingFeedback,
	useUpdateFeedbackSettings,
} from "#/hooks/useFeedback";
import { requireStaffGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";

export const Route = createFileRoute("/_app/admin/feedback/reservations/")({
	beforeLoad: async ({ context }) => {
		await requireStaffGuard(context);
	},
	component: BookingFeedbackPage,
});

const PAGE_SIZE = 50;
type Period = "90" | "365";

function BookingFeedbackPage() {
	const { t } = useTranslation();
	const { isAdmin } = useIsAdmin();
	return (
		<PageContainer width="wide">
			<PageHeader
				title={t("varaustenPalaute", "Varausten palaute")}
				subtitle={
					isAdmin
						? t(
								"varaustenPalauteKuvaus",
								"Varaajilta kysytään varauksen jälkeen, miten se meni, montako osallistujaa oli ja oliko ongelmia tai rikkoutunutta.",
							)
						: t(
								"varaustenPalauteKuvausModeraattori",
								"Palaute varauksista, jotka koskevat valvomiasi tiloja ja välineitä.",
							)
				}
			/>
			<FeedbackTabs />
			{isAdmin && <BookingFeedbackSettings />}
			<Summary />
			<Answers />
		</PageContainer>
	);
}

function BookingFeedbackSettings() {
	const { t } = useTranslation();
	const { formatDateOnly } = useDateFormatter();
	const { data: settings } = useFeedbackSettings();
	const save = useUpdateFeedbackSettings();
	const [enabled, setEnabled] = useState(false);
	const id = useId();

	useEffect(() => {
		if (settings) setEnabled(settings.reservation_feedback_enabled);
	}, [settings]);

	if (!settings) return null;
	const changed = enabled !== settings.reservation_feedback_enabled;

	return (
		<details className="group rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
			<summary className="focus-ring flex cursor-pointer select-none flex-wrap items-center gap-2 text-sm font-medium">
				{t("palautteenAsetukset", "Palautteen asetukset")}
				{settings.reservation_feedback_enabled ? (
					<StatusChip variant="success">{t("kaytossa", "Käytössä")}</StatusChip>
				) : (
					<StatusChip variant="neutral">
						{t("poisPaalta", "Pois päältä")}
					</StatusChip>
				)}
				{settings.reservation_feedback_started_at && (
					<span className="text-xs font-normal text-stone-600 dark:text-stone-400">
						{t("kaytossaAlkaen", "alkaen {{date}}", {
							date: formatDateOnly(settings.reservation_feedback_started_at),
						})}
					</span>
				)}
			</summary>
			<form
				className="mt-4 space-y-4"
				onSubmit={(e) => {
					e.preventDefault();
					save.mutate({ reservation_feedback_enabled: enabled });
				}}
			>
				<label
					htmlFor={id}
					className="flex items-start gap-2 text-sm font-medium"
				>
					<input
						id={id}
						type="checkbox"
						checked={enabled}
						onChange={(e) => setEnabled(e.target.checked)}
						className="mt-0.5 h-4 w-4 cursor-pointer accent-purple-600"
					/>
					<span>
						{t("kysyVaraajilta", "Kysy varaajilta palautetta")}
						<span className="block text-xs font-normal text-stone-600 dark:text-stone-400">
							{t(
								"kysyVaraajiltaOhje",
								"Koskee varauksia, jotka päättyvät käyttöönoton jälkeen. Kysymys näkyy varaajan etusivulla, ja sähköposti lähtee seuraavana aamuna klo 9 (toistuvasta varauksesta enintään kerran 30 päivässä).",
							)}
						</span>
					</span>
				</label>
				{save.isError && (
					<p role="alert" className="text-xs text-red-600 dark:text-red-400">
						{save.error.message}
					</p>
				)}
				<div className="flex items-center gap-3">
					<Button type="submit" disabled={!changed || save.isPending}>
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

function Summary() {
	const { t, i18n } = useTranslation();
	const [period, setPeriod] = useState<Period>("90");
	const { data, isLoading, isError } = useBookingFeedbackSummary(
		Number(period),
	);
	const number = new Intl.NumberFormat(i18n.language, {
		maximumFractionDigits: 1,
		minimumFractionDigits: 1,
	});

	return (
		<section className="space-y-3">
			<div className="flex flex-wrap items-center justify-between gap-2">
				<h2 className="text-lg font-semibold">
					{t("tiloittain", "Tiloittain")}
				</h2>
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
			) : data.length === 0 ? (
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t("eiVastauksiaJaksolla", "Ei vastauksia tällä jaksolla.")}
				</p>
			) : (
				<Panel
					title={t(
						"vastauksetJaArvosanatTiloittain",
						"Vastaukset ja arvosanojen keskiarvo",
					)}
				>
					<BarList
						rows={data.map((row) => ({
							key: row.resource_id,
							label: row.name,
							value: row.answers,
							detail: [
								t("vastaustaCount", "{{count}} vastausta", {
									count: row.answers,
								}),
								row.average_rating == null
									? null
									: t("keskiarvoN", "ka. {{value}}", {
											value: number.format(row.average_rating),
										}),
								row.average_attendees == null
									? null
									: t("henkeaKeskimaarin", "{{value}} hlö keskim.", {
											value: Math.round(row.average_attendees),
										}),
								row.problems > 0
									? t("ongelmaaCount", "{{count}} ongelmaa", {
											count: row.problems,
										})
									: null,
							]
								.filter(Boolean)
								.join(" · "),
						}))}
					/>
				</Panel>
			)}
		</section>
	);
}

function Answers() {
	const { t } = useTranslation();
	const [status, setStatus] = useState<HandledFilter>("open");
	const [problemsOnly, setProblemsOnly] = useState(false);
	const [query, setQuery] = useState("");
	const [limit, setLimit] = useState(PAGE_SIZE);
	const q = useDeferredValue(query.trim());
	const { data, isLoading, isError, isFetching } = useBookingFeedback({
		status,
		problemsOnly,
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
						{ value: "open", label: t("avoimet", "Avoimet") },
						{ value: "handled", label: t("kasitellyt", "Käsitellyt") },
						{ value: "all", label: t("kaikki", "Kaikki") },
					]}
				/>
				<label className="flex items-center gap-2 text-sm">
					<input
						type="checkbox"
						checked={problemsOnly}
						onChange={(e) => {
							setProblemsOnly(e.target.checked);
							setLimit(PAGE_SIZE);
						}}
						className="h-4 w-4 cursor-pointer accent-purple-600"
					/>
					{t("vainOngelmat", "Vain ongelmat ja rikkoutuneet")}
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
							"haeVarauksenPalautettaPlaceholder",
							"Hae varauksella, nimellä tai tekstillä",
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

function AnswerRow({ item }: { item: ReservationFeedback }) {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const update = useUpdateBookingFeedback();
	const handled = Boolean(item.handled_at);

	return (
		<li className="space-y-3 px-4 py-3">
			<div className="flex flex-wrap items-start gap-x-3 gap-y-2">
				<div className="min-w-0 flex-1">
					<BookingFeedbackAnswer item={item} />
				</div>
				<div className="flex flex-wrap items-center gap-2">
					<FeedbackStatusChip handled={handled} />
					<Button
						variant="outline"
						size="sm"
						disabled={update.isPending}
						onClick={() =>
							update.mutate({ id: item.id, update: { handled: !handled } })
						}
					>
						{handled
							? t("avaaUudelleen", "Avaa uudelleen")
							: t("merkitseKasitellyksi", "Merkitse käsitellyksi")}
					</Button>
				</div>
			</div>
			<div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs">
				<span className="text-stone-600 dark:text-stone-400">
					{t("vastattuAjalla", "Vastattu {{date}}", {
						date: formatDateTime(item.answered_at),
					})}
				</span>
				<Link
					to="/reservations/$id"
					params={{ id: item.reservation_id }}
					className="inline-flex items-center gap-1 font-medium text-purple-700 hover:underline dark:text-purple-400"
				>
					{t("avaaVaraus", "Avaa varaus")}
					<ExternalLink size={12} aria-hidden="true" />
				</Link>
			</div>
			<details>
				<summary className="focus-ring w-fit cursor-pointer text-xs font-medium text-stone-700 dark:text-stone-300">
					{t("muistiinpanotJaKasittely", "Muistiinpanot ja käsittely")}
				</summary>
				<div className="mt-2">
					<HandledControls
						handledAt={item.handled_at}
						handledByName={item.handled_by_name}
						adminNotes={item.admin_notes}
						pending={update.isPending}
						error={update.error?.message ?? null}
						onChange={(change) =>
							update.mutate({ id: item.id, update: change })
						}
					/>
				</div>
			</details>
		</li>
	);
}
