import { createFileRoute, Link } from "@tanstack/react-router";
import { Bug, Loader2, MessageSquareReply, Search } from "lucide-react";
import { useDeferredValue, useState } from "react";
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
import { type HandledFilter, useBugReports } from "#/hooks/useFeedback";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";

export const Route = createFileRoute("/_app/admin/feedback/bugs/")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: BugReportList,
});

const PAGE_SIZE = 50;

function firstLine(text: string): string {
	return text.split("\n", 1)[0];
}

function BugReportList() {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const [status, setStatus] = useState<HandledFilter>("open");
	const [query, setQuery] = useState("");
	const [limit, setLimit] = useState(PAGE_SIZE);
	const q = useDeferredValue(query.trim());
	const { data, isLoading, isError, isFetching } = useBugReports({
		status,
		q,
		limit,
	});

	return (
		<PageContainer width="wide">
			<PageHeader
				title={t("virheilmoitukset", "Virheilmoitukset")}
				subtitle={
					data &&
					t("ilmoituksiaMaara", "{{count}} ilmoitusta", { count: data.total })
				}
			/>

			<FeedbackTabs />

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
						aria-label={t("haeIlmoituksia", "Hae ilmoituksia")}
						placeholder={t(
							"haeIlmoituksiaPlaceholder",
							"Hae tekstillä, nimellä tai sähköpostilla",
						)}
						className="pl-8"
					/>
				</div>
			</FilterBar>

			{isLoading ? (
				<div className="flex items-center gap-2 py-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span>{t("ladataan", "Ladataan...")}</span>
				</div>
			) : isError || !data ? (
				<Callout variant="danger">
					{t("palautteenHakuEpaonnistui", "Palautteen hakeminen epäonnistui.")}
				</Callout>
			) : data.items.length === 0 ? (
				<EmptyState
					icon={Bug}
					title={
						q
							? t("eiHakutuloksia", "Ei hakutuloksia")
							: status === "open"
								? t("eiAvoimiaIlmoituksia", "Ei avoimia ilmoituksia")
								: t("eiIlmoituksia", "Ei ilmoituksia")
					}
				/>
			) : (
				<>
					<ul className="divide-y divide-stone-200 overflow-hidden rounded-md border-2 border-stone-800 bg-stone-50 dark:divide-stone-800 dark:border-stone-300 dark:bg-stone-900">
						{data.items.map((report) => (
							<li key={report.id}>
								<Link
									to="/admin/feedback/bugs/$id"
									params={{ id: report.id }}
									className="focus-ring flex flex-col gap-1 px-4 py-3 hover:bg-stone-100 sm:flex-row sm:items-start sm:gap-4 dark:hover:bg-stone-800/60"
								>
									<div className="min-w-0 flex-1 space-y-1">
										<p className="truncate text-sm font-medium text-stone-900 dark:text-stone-100">
											{firstLine(report.message)}
										</p>
										<p className="flex flex-wrap items-center gap-x-2 text-xs text-stone-600 dark:text-stone-400">
											<span>{formatDateTime(report.created_at)}</span>
											<span aria-hidden="true">·</span>
											<span>
												{report.user_name ||
													report.user_email ||
													t("vieras", "Vieras")}
											</span>
											{report.page && (
												<>
													<span aria-hidden="true">·</span>
													<span className="break-all font-mono">
														{report.page}
													</span>
												</>
											)}
											{report.wants_reply && (
												<>
													<span aria-hidden="true">·</span>
													<span className="inline-flex items-center gap-1">
														<MessageSquareReply size={12} aria-hidden="true" />
														{t("haluaaVastauksen", "Haluaa vastauksen")}
													</span>
												</>
											)}
										</p>
									</div>
									<FeedbackStatusChip handled={Boolean(report.handled_at)} />
								</Link>
							</li>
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
		</PageContainer>
	);
}
