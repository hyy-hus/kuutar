import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { authKeys } from "#/hooks/useAuth";
import { resourceKeys } from "#/hooks/useResorces";

export type BookingSettings = components["schemas"]["BookingSettings"];
export type UpdateBookingSettings =
	components["schemas"]["UpdateBookingSettings"];
export type ProfileSettings = components["schemas"]["ProfileSettings"];

export const settingsKeys = {
	all: ["settings"] as const,
	booking: () => [...settingsKeys.all, "booking"] as const,
	profile: () => [...settingsKeys.all, "profile"] as const,
};

/** The system-wide booking settings: the default booking window and where it stands now,
 * and whether reminder emails are on */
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
		/** What is left out stays as it is */
		mutationFn: async (body: UpdateBookingSettings) => {
			const { data, error } = await api.PUT("/settings/booking", { body });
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

/** How often users check their profile (#35); a null interval means never */
export function useProfileSettings() {
	return useQuery({
		queryKey: settingsKeys.profile(),
		queryFn: async () => {
			const { data, error } = await api.GET("/settings/profile");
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

export function useUpdateProfileSettings() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async (body: ProfileSettings) => {
			const { data, error } = await api.PUT("/settings/profile", { body });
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
			queryClient.setQueryData(settingsKeys.profile(), data);
			// Whether the admin's own check is due may have changed
			queryClient.invalidateQueries({ queryKey: authKeys.me() });
		},
	});
}
