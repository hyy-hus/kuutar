import { useQuery } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";

export type AuditEvent = components["schemas"]["AuditEvent"];
export type AuditPage = components["schemas"]["AuditPage"];

export const AUDIT_PAGE_SIZE = 50;

export interface AuditFilters {
	person?: string;
	targetType?: string;
	/** Local dates, `YYYY-MM-DD`, both included */
	from?: string;
	to?: string;
	failed?: boolean;
	page?: number;
}

/** Start of a local day as an ISO instant; `addDays` moves it */
function dayStart(date: string, addDays = 0): string {
	const [y, m, d] = date.split("-").map(Number);
	return new Date(y, m - 1, d + addDays).toISOString();
}

export function useAuditEvents(filters: AuditFilters) {
	return useQuery({
		queryKey: ["audit", filters] as const,
		queryFn: async () => {
			const { data, error } = await api.GET("/audit", {
				params: {
					query: {
						person: filters.person,
						target_type: filters.targetType,
						from: filters.from ? dayStart(filters.from) : undefined,
						to: filters.to ? dayStart(filters.to, 1) : undefined,
						failed: filters.failed || undefined,
						page: filters.page,
					},
				},
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"tapahtumienHakuEpaonnistui",
						"Tapahtumien hakeminen epäonnistui.",
					),
				);
			return data;
		},
		placeholderData: (previous) => previous,
	});
}
