import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { apiErrorMessage } from "#/utils/apiError";

export type DeliverySummary = components["schemas"]["DeliverySummary"];
export type DeliveryCounts = components["schemas"]["DeliveryCounts"];
export type FailedEmail = components["schemas"]["FailedEmail"];
export type EmailSyncReport = components["schemas"]["SyncReport"];

export const emailDeliveryKeys = {
	all: ["email-delivery"] as const,
	summary: (days: number) => ["email-delivery", days] as const,
};

/** How email delivery went over the last `days` days (admins only) */
export function useEmailDelivery(days: number) {
	return useQuery({
		queryKey: emailDeliveryKeys.summary(days),
		queryFn: async () => {
			const { data, error } = await api.GET("/email/delivery", {
				params: { query: { days } },
			});
			if (error || !data) {
				throw new Error(
					i18next.t(
						"toimitustilanHakuEpaonnistui",
						"Sähköpostien toimitustilan hakeminen epäonnistui.",
					),
				);
			}
			return data;
		},
	});
}

/** Reads delivery statuses from the mail service now */
export function useSyncEmailStatus() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async () => {
			const { data, error } = await api.POST("/email/sync");
			if (error || !data) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"tilojenPaivitysEpaonnistui",
							"Toimitustilojen päivittäminen epäonnistui.",
						),
					),
				);
			}
			return data;
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: emailDeliveryKeys.all });
		},
	});
}

export type BlockedAddress = components["schemas"]["BlockedAddress"];

export const emailBlockKeys = { all: ["email-blocks"] as const };

/** Addresses that are no longer emailed because they do not exist (admins only) */
export function useEmailBlocks() {
	return useQuery({
		queryKey: emailBlockKeys.all,
		queryFn: async () => {
			const { data, error } = await api.GET("/email/blocks");
			if (error || !data) {
				throw new Error(
					i18next.t(
						"estojenHakuEpaonnistui",
						"Toimimattomien osoitteiden hakeminen epäonnistui.",
					),
				);
			}
			return data;
		},
	});
}

/** Emails a blocked address again; the next status sync blocks it again if it still fails */
export function useRemoveEmailBlock() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (email: string) => {
			const { error } = await api.POST("/email/blocks/remove", {
				body: { email },
			});
			if (error) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"estonPoistoEpaonnistui",
							"Eston poistaminen epäonnistui.",
						),
					),
				);
			}
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: emailBlockKeys.all });
		},
	});
}
