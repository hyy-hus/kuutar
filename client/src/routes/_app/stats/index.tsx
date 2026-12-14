import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Callout } from "#/components/Callout";
import { ResourceFilter } from "#/components/calendar/ResourceFilter";
import { FilterBar } from "#/components/FilterBar";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { PeriodNavigator } from "#/components/PeriodNavigator";
import { FeedbackSection } from "#/components/stats/FeedbackSection";
import {
	AdminSection,
	MySection,
	UsageSection,
} from "#/components/stats/Sections";
import { useCollections } from "#/hooks/useCollections";
import { useResources } from "#/hooks/useResorces";
import { useStats } from "#/hooks/useStats";
import {
	getStatsPeriod,
	parseResourceIds,
	parseStatsLength,
	STATS_LENGTHS,
	type StatsLength,
} from "#/utils/statsUtils";

interface StatsSearch {
	start_date?: string;
	months?: StatsLength;
	/** Selected resources; missing means all */
	resources?: string[];
}

export const Route = createFileRoute("/_app/stats/")({
	validateSearch: (search: Record<string, unknown>): StatsSearch => ({
		start_date:
			typeof search.start_date === "string" ? search.start_date : undefined,
		months:
			search.months === undefined ? undefined : parseStatsLength(search.months),
		resources: parseResourceIds(search.resources),
	}),
	component: StatsPage,
});

function StatsPage() {
	const { t } = useTranslation();
	const search = Route.useSearch();
	const navigate = useNavigate({ from: Route.fullPath });
	const { data: resources } = useResources();
	const { data: collections } = useCollections();

	const length = search.months ?? parseStatsLength(undefined);
	const period = useMemo(
		() => getStatsPeriod(search.start_date, length),
		[search.start_date, length],
	);
	const allIds = useMemo(() => resources?.map((r) => r.id) ?? [], [resources]);
	const selectedIds = search.resources ?? allIds;
	// Everything selected is the same as no filter; keep the request (and cache key) short
	const filtered =
		search.resources !== undefined &&
		!(
			search.resources.length === allIds.length &&
			allIds.every((id) => search.resources?.includes(id))
		);

	const {
		data: stats,
		isLoading,
		isError,
	} = useStats({
		from: period.from,
		to: period.to,
		resources: filtered ? search.resources : undefined,
	});

	const update = (next: Partial<StatsSearch>) =>
		navigate({ search: (prev) => ({ ...prev, ...next }), replace: true });

	return (
		<PageContainer>
			<PageHeader title={t("tilastot", "Tilastot")} />

			<FilterBar
				actions={
					<ResourceFilter
						resources={resources ?? []}
						collections={collections ?? []}
						selectedIds={selectedIds}
						onChange={(ids) => update({ resources: ids })}
					/>
				}
			>
				<PeriodNavigator
					start={period.start}
					months={length}
					lengths={STATS_LENGTHS}
					onChange={({ start_date, months }) =>
						update({
							...(start_date !== undefined && { start_date }),
							...(months !== undefined && { months }),
						})
					}
				/>
			</FilterBar>

			{isLoading ? (
				<output className="p-12 flex flex-col items-center justify-center gap-3 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={24} />
					<span className="text-sm">
						{t("ladataanTilastoja", "Ladataan tilastoja...")}
					</span>
				</output>
			) : isError || !stats ? (
				<Callout variant="danger">
					{t(
						"tilastojenLataaminenEponnistuiYritMyhemminUudelleen",
						"Tilastojen lataaminen epäonnistui. Yritä myöhemmin uudelleen.",
					)}
				</Callout>
			) : (
				<>
					{/* Admins see every resource here, private ones included */}
					<UsageSection
						stats={stats.admin?.usage ?? stats.public}
						bucket={stats.bucket}
						includesPrivate={!!stats.admin}
						newUsers={stats.admin?.new_users}
					/>
					{stats.me && <MySection stats={stats.me} bucket={stats.bucket} />}
					{stats.admin && (
						<AdminSection
							stats={stats.admin}
							bucket={stats.bucket}
							from={stats.from}
						/>
					)}
					{stats.admin && (
						<FeedbackSection
							stats={stats.admin.feedback}
							bucket={stats.bucket}
						/>
					)}
				</>
			)}
		</PageContainer>
	);
}
