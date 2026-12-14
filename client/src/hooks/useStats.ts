import { keepPreviousData, useQuery } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { useMe } from "#/hooks/useAuth";

export type StatsResponse = components["schemas"]["StatsResponse"];
export type UsageStats = components["schemas"]["UsageStats"];
export type MyStats = components["schemas"]["MyStats"];
export type AdminStats = components["schemas"]["AdminStats"];
export type TrendPoint = components["schemas"]["TrendPoint"];
export type HeatCell = components["schemas"]["HeatCell"];
export type ResourceUsage = components["schemas"]["ResourceUsage"];
export type FeedbackStats = components["schemas"]["FeedbackStats"];

export interface StatsParams {
	/** Start of the period, ISO (inclusive) */
	from: string;
	/** End of the period, ISO (exclusive) */
	to: string;
	/** Selected resources; undefined means all */
	resources?: string[];
}

export const statsKeys = {
	all: ["stats"] as const,
	summary: (params: StatsParams, viewer: string) =>
		[
			...statsKeys.all,
			"summary",
			params.from,
			params.to,
			params.resources?.join(",") ?? "all",
			viewer,
		] as const,
};

export function useStats(params: StatsParams) {
	const me = useMe();

	return useQuery({
		// The response differs per viewer, so keep their caches apart
		queryKey: statsKeys.summary(params, me.data?.id ?? "guest"),
		enabled: !me.isLoading,
		queryFn: async () => {
			const { data, error } = await api.GET("/stats", {
				params: {
					query: {
						from: params.from,
						to: params.to,
						resources: params.resources?.join(","),
					},
				},
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"tilastojenHakuEpaonnistui",
						"Tilastojen haku epäonnistui.",
					),
				);
			return data;
		},
		// Keep the figures on screen while the next period loads
		placeholderData: keepPreviousData,
		staleTime: 1000 * 60 * 5, // Cache stats for 5 minutes
	});
}
