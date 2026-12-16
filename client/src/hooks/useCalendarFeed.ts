import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";

export const calendarFeedKeys = {
	feed: () => ["calendar-feed"] as const,
};

/** The secret token of the user's own calendar feed, created on first request (#31) */
export function useCalendarFeed({
	enabled = true,
}: {
	enabled?: boolean;
} = {}) {
	return useQuery({
		queryKey: calendarFeedKeys.feed(),
		queryFn: async () => {
			const { data, error } = await api.GET("/calendar/feed");
			if (error || !data)
				throw new Error(
					i18next.t(
						"kalenterilinkinHakuEpaonnistui",
						"Kalenterilinkin hakeminen epäonnistui.",
					),
				);
			return data;
		},
		staleTime: Infinity,
		enabled,
	});
}

/** Replaces the feed link; the old one stops working */
export function useResetCalendarFeed() {
	const queryClient = useQueryClient();
	return useMutation({
		mutationFn: async () => {
			const { data, error } = await api.POST("/calendar/feed/reset");
			if (error || !data)
				throw new Error(
					i18next.t(
						"kalenterilinkinUusiminenEpaonnistui",
						"Uuden kalenterilinkin luominen epäonnistui.",
					),
				);
			return data;
		},
		onSuccess: (data) => {
			queryClient.setQueryData(calendarFeedKeys.feed(), data);
		},
	});
}

/** Downloads a reservation's bookings as an .ics file */
export function useDownloadReservationIcs() {
	return useMutation({
		mutationFn: async (id: string) => {
			const { data, error } = await api.GET("/reservations/{id}/calendar.ics", {
				params: { path: { id } },
				parseAs: "blob",
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"kalenteritiedostonLatausEpaonnistui",
						"Kalenteritiedoston lataaminen epäonnistui.",
					),
				);
			const url = URL.createObjectURL(data);
			const link = document.createElement("a");
			link.href = url;
			link.download = "varaus.ics";
			document.body.append(link);
			link.click();
			link.remove();
			URL.revokeObjectURL(url);
		},
	});
}
