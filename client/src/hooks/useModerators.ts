import { useQuery } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";

export type Moderators = components["schemas"]["Moderators"];

/** Who moderates a resource or a collection directly (admins only) */
export function useModerators(
	target: { kind: "resource" | "collection"; id: string },
	options?: { enabled?: boolean },
) {
	return useQuery({
		queryKey: ["moderators", target.kind, target.id] as const,
		queryFn: async () => {
			const { data, error } =
				target.kind === "resource"
					? await api.GET("/resources/{id}/moderators", {
							params: { path: { id: target.id } },
						})
					: await api.GET("/collections/{id}/moderators", {
							params: { path: { id: target.id } },
						});
			if (error || !data)
				throw new Error(
					i18next.t(
						"moderaattorienHakuEpaonnistui",
						"Moderaattorien hakeminen epäonnistui.",
					),
				);
			return data;
		},
		enabled: (options?.enabled ?? true) && Boolean(target.id),
		// Saved in the resource or collection form; always read fresh when it opens
		staleTime: 0,
	});
}
