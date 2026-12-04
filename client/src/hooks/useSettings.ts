import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { resourceKeys } from "#/hooks/useResorces";
import type { WindowRule } from "#/utils/bookingWindow";

export type BookingSettings = components["schemas"]["BookingSettings"];

export const settingsKeys = {
	all: ["settings"] as const,
	booking: () => [...settingsKeys.all, "booking"] as const,
};

/** The system-wide booking settings: the default booking window and where it stands now */
export function useBookingSettings() {
	return useQuery({
		queryKey: settingsKeys.booking(),
		queryFn: async () => {
			const { data, error } = await api.GET("/settings/booking");
			if (error || !data)
				throw new Error(
					i18next.t(
						"asetustenHakuEpaonnistui",
						"Asetusten hakeminen epäonnistui.",
					),
				);
			return data;
		},
		staleTime: 1000 * 60 * 5,
	});
}

export function useUpdateBookingSettings() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (booking_window: WindowRule) => {
			const { data, error } = await api.PUT("/settings/booking", {
				body: { booking_window },
			});
			if (error || !data)
				throw new Error(
					(error as { error?: string } | undefined)?.error ||
						i18next.t(
							"asetustenTallennusEpaonnistui",
							"Asetusten tallentaminen epäonnistui.",
						),
				);
			return data;
		},
		onSuccess: (data) => {
			queryClient.setQueryData(settingsKeys.booking(), data);
			// Resources that follow the default have a new window too
			queryClient.invalidateQueries({ queryKey: resourceKeys.all });
		},
	});
}
