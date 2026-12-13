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
export type SurveyAnswer = components["schemas"]["SurveyAnswer"];
export type SurveyResponse = components["schemas"]["SurveyResponse"];
export type SurveySummary = components["schemas"]["SurveySummary"];
export type FeedbackSettings = components["schemas"]["FeedbackSettings"];
export type UpdateFeedbackSettings =
	components["schemas"]["UpdateFeedbackSettings"];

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
	settings: () => [...feedbackKeys.all, "settings"] as const,
	surveyPrompt: () => [...feedbackKeys.all, "survey-prompt"] as const,
	surveys: () => [...feedbackKeys.all, "surveys"] as const,
	surveyList: (params: SurveyListParams) =>
		[...feedbackKeys.surveys(), "list", params] as const,
	surveySummary: (from: string) =>
		[...feedbackKeys.surveys(), "summary", from] as const,
};

export interface SurveyListParams {
	status: HandledFilter;
	hasText: boolean;
	q?: string;
	limit?: number;
}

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

const saveError = (error: unknown) =>
	new Error(
		apiErrorMessage(
			error,
			i18next.t("tallennusEpaonnistui", "Tallennus epäonnistui."),
		),
	);

/** Whether to show the survey card; a failed check just hides it */
export function useSurveyPrompt({ enabled }: { enabled: boolean }) {
	return useQuery({
		queryKey: feedbackKeys.surveyPrompt(),
		queryFn: async () => {
			const { data } = await api.GET("/feedback/survey/prompt");
			return data?.show ?? false;
		},
		enabled,
		staleTime: 1000 * 60 * 30,
	});
}

/** Sends an answer. The prompt query is left alone so the card can show its thanks. */
export function useAnswerSurvey() {
	return useMutation({
		mutationFn: async (answer: SurveyAnswer) => {
			const { error, response } = await api.POST("/feedback/survey", {
				body: answer,
			});
			if (!response.ok) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"vastauksenLahetysEpaonnistui",
							"Vastauksen lähettäminen epäonnistui.",
						),
					),
				);
			}
		},
	});
}

export function useDismissSurvey() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async () => {
			await api.POST("/feedback/survey/dismiss");
		},
		// Hide at once; if the call failed the card simply comes back on a later visit
		onMutate: () =>
			queryClient.setQueryData(feedbackKeys.surveyPrompt(), false),
	});
}

export function useSurveyResponses(params: SurveyListParams) {
	return useQuery({
		queryKey: feedbackKeys.surveyList(params),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/surveys", {
				params: {
					query: {
						status: params.status,
						has_text: params.hasText,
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

/** Ratings since `from` (ISO), up to now */
export function useSurveySummary(from: string) {
	return useQuery({
		queryKey: feedbackKeys.surveySummary(from),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/surveys/summary", {
				params: { query: { from } },
			});
			if (error || !data) throw loadError();
			return data;
		},
	});
}

export function useUpdateSurveyResponse() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async ({
			id,
			update,
		}: {
			id: string;
			update: HandledUpdate;
		}) => {
			const { data, error } = await api.PATCH("/feedback/surveys/{id}", {
				params: { path: { id } },
				body: update,
			});
			if (error || !data) throw saveError(error);
			return data;
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: feedbackKeys.surveys() });
			queryClient.invalidateQueries({ queryKey: feedbackKeys.counts() });
		},
	});
}

export function useFeedbackSettings() {
	return useQuery({
		queryKey: feedbackKeys.settings(),
		queryFn: async () => {
			const { data, error } = await api.GET("/feedback/settings");
			if (error || !data) throw loadError();
			return data;
		},
	});
}

export function useUpdateFeedbackSettings() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (settings: UpdateFeedbackSettings) => {
			const { data, error } = await api.PUT("/feedback/settings", {
				body: settings,
			});
			if (error || !data) throw saveError(error);
			return data;
		},
		onSuccess: (saved) => {
			queryClient.setQueryData(feedbackKeys.settings(), saved);
			queryClient.invalidateQueries({ queryKey: feedbackKeys.surveyPrompt() });
		},
	});
}
