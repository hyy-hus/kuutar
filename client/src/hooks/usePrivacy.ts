import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { reservationKeys } from "#/hooks/useReservations";
import { userKeys } from "#/hooks/useUsers";
import { apiErrorMessage } from "#/utils/apiError";

export type PrivacySearchResult = components["schemas"]["PrivacySearchResult"];
export type PrivacyAccount = components["schemas"]["PrivacyAccount"];
export type PrivacyMention = components["schemas"]["PrivacyMention"];
export type MentionSource = components["schemas"]["MentionSource"];
export type PrivacyReport = components["schemas"]["PrivacyReport"];
export type AnonymizeResult = components["schemas"]["AnonymizeResult"];

/** Shortest search the API answers */
export const PRIVACY_MIN_QUERY = 3;

export const privacyKeys = {
	all: ["privacy"] as const,
	search: (q: string) => ["privacy", "search", q] as const,
	report: (id: string) => ["privacy", "report", id] as const,
};

/** Accounts and stored fields that contain `q`; idle until `q` is long enough */
export function usePrivacySearch(q: string) {
	const query = q.trim();
	return useQuery({
		queryKey: privacyKeys.search(query),
		queryFn: async () => {
			const { data, error } = await api.GET("/privacy/search", {
				params: { query: { q: query } },
			});
			if (error || !data)
				throw new Error(
					i18next.t("henkilotietoHakuEpaonnistui", "Haku epäonnistui."),
				);
			return data;
		},
		enabled: query.length >= PRIVACY_MIN_QUERY,
		// Personal data: fetched fresh for each look, not kept around
		gcTime: 0,
	});
}

/** Everything stored about one account */
export function usePrivacyReport(id: string) {
	return useQuery({
		queryKey: privacyKeys.report(id),
		queryFn: async () => {
			const { data, error } = await api.GET("/privacy/users/{id}", {
				params: { path: { id } },
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"henkilotietojenHakuEpaonnistui",
						"Henkilön tietojen hakeminen epäonnistui.",
					),
				);
			return data;
		},
		gcTime: 0,
	});
}

/**
 * Anonymizes an account for good; `confirmEmail` must be its current email. The account's
 * report is left as it was, so the page keeps showing the result until the dialog is closed;
 * refetch it then.
 */
export function useAnonymizeUser(id: string) {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (confirmEmail: string) => {
			const { data, error } = await api.POST("/privacy/users/{id}/anonymize", {
				params: { path: { id } },
				body: { confirm_email: confirmEmail },
			});
			if (error || !data)
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t("anonymisointiEpaonnistui", "Anonymisointi epäonnistui."),
					),
				);
			return data;
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: ["privacy", "search"] });
			queryClient.invalidateQueries({ queryKey: userKeys.all });
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
		},
	});
}

/** Clears one stored field found by the search */
export function useClearField() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (
			mention: Pick<PrivacyMention, "source" | "id" | "field">,
		) => {
			const { error, response } = await api.POST("/privacy/clear-field", {
				body: { source: mention.source, id: mention.id, field: mention.field },
			});
			if (error || !response.ok)
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"kentanTyhjennysEpaonnistui",
							"Kentän tyhjentäminen epäonnistui.",
						),
					),
				);
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: privacyKeys.all });
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
		},
	});
}
