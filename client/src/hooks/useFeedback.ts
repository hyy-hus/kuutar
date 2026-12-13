import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { apiErrorMessage } from "#/utils/apiError";

export type NewBugReport = components["schemas"]["NewBugReport"];
export type BugReport = components["schemas"]["BugReport"];
export type BugReportSummary = components["schemas"]["BugReportSummary"];
export type HandledFilter = components["schemas"]["HandledFilter"];
export type HandledUpdate = components["schemas"]["HandledUpdate"];

export interface FeedbackListParams {
	status: HandledFilter;
	q?: string;
	limit?: number;
}

export const feedbackKeys = {
	all: ["feedback"] as const,
	counts: () => [...feedbackKeys.all, "counts"] as const,
	bugReports: () => [...feedbackKeys.all, "bug-reports"] as const,
	bugReportList: (params: FeedbackListParams) =>
		[...feedbackKeys.bugReports(), "list", params] as const,
	bugReport: (id: string) =>
		[...feedbackKeys.bugReports(), "detail", id] as const,
};

export function useSubmitBugReport() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (report: NewBugReport) => {
			const { error, response } = await api.POST("/feedback/bug-reports", {
				body: report,
			});
			if (!response.ok) {
				throw new Error(
					response.status === 429
						? i18next.t(
								"liianMontaIlmoitusta",
								"Olet lähettänyt monta ilmoitusta lyhyessä ajassa. Yritä hetken päästä uudelleen.",
							)
						: apiErrorMessage(
								error,
								i18next.t(
									"ilmoituksenLahetysEpaonnistui",
									"Ilmoituksen lähettäminen epäonnistui.",
								),
							),
				);
			}
		},
		onSuccess: () =>
			queryClient.invalidateQueries({ queryKey: feedbackKeys.all }),
	});
}

/** Unhandled feedback for the sidebar badge; no polling, like the news badge */
export function useFeedbackCounts({ enabled }: { enabled: boolean }) {
	return useQuery({
		queryKey: feedbackKeys.counts(),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/counts");
			if (error || !data) throw new Error("feedback counts");
			return data;
		},
		enabled,
		staleTime: 1000 * 60 * 5,
	});
}

const loadError = () =>
	new Error(
		i18next.t("palautteenHakuEpaonnistui", "Palautteen hakeminen epäonnistui."),
	);

export function useBugReports(params: FeedbackListParams) {
	return useQuery({
		queryKey: feedbackKeys.bugReportList(params),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/bug-reports", {
				params: {
					query: {
						status: params.status,
						q: params.q || undefined,
						limit: params.limit,
					},
				},
			});
			if (error || !data) throw loadError();
			return data;
		},
		placeholderData: (previous) => previous,
	});
}

export function useBugReport(id: string) {
	return useQuery({
		queryKey: feedbackKeys.bugReport(id),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/bug-reports/{id}", {
				params: { path: { id } },
			});
			if (error || !data) throw loadError();
			return data;
		},
	});
}

export function useUpdateBugReport(id: string) {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (update: HandledUpdate) => {
			const { data, error } = await api.PATCH("/feedback/bug-reports/{id}", {
				params: { path: { id } },
				body: update,
			});
			if (error || !data) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t("tallennusEpaonnistui", "Tallennus epäonnistui."),
					),
				);
			}
			return data;
		},
		onSuccess: (updated) => {
			queryClient.setQueryData(feedbackKeys.bugReport(id), updated);
			queryClient.invalidateQueries({ queryKey: feedbackKeys.bugReports() });
			queryClient.invalidateQueries({ queryKey: feedbackKeys.counts() });
		},
	});
}
