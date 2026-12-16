import { useQuery } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";

export type PrivacySearchResult = components["schemas"]["PrivacySearchResult"];
export type PrivacyAccount = components["schemas"]["PrivacyAccount"];
export type PrivacyMention = components["schemas"]["PrivacyMention"];
export type MentionSource = components["schemas"]["MentionSource"];
export type PrivacyReport = components["schemas"]["PrivacyReport"];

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
