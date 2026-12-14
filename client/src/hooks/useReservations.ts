import {
	useMutation,
	useQueries,
	useQuery,
	useQueryClient,
} from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { reservableBlockKeys } from "#/hooks/useReservableBlocks";
import { apiErrorMessage } from "#/utils/apiError";
import { formatYYYYMMDD } from "#/utils/date";
import { mergeReservations } from "#/utils/mergeReservations";
import { splitRange } from "#/utils/period";

/** Longest span one `/reservations` listing may cover (the server allows 365 days) */
const MAX_LISTING_DAYS = 365;

// Schema Type Exports
export type Reservation = components["schemas"]["Reservation"];
export type ReservationWithOccurrences =
	components["schemas"]["ReservationWithOccurrences"];
export type CreateReservationPayload =
	components["schemas"]["CreateReservationPayload"];
export type UpdateReservationPayload =
	components["schemas"]["UpdateReservationPayload"];
export type ReservationStatus = components["schemas"]["ReservationStatus"];
export type CreateOccurrencePayload =
	components["schemas"]["CreateOccurrencePayload"];
export type Occurrence = components["schemas"]["Occurrence"];

// Batch Import/Export Schema Types
export type PortableReservationImport =
	components["schemas"]["PortableReservationImport"];
export type PortableOccurrenceImport =
	components["schemas"]["PortableOccurrenceImport"];
export type BatchImportReport = components["schemas"]["BatchImportReport"];

export interface ReservationFilterParams {
	startDate: string;
	endDate: string;
	resourceId?: string;
	status?: ReservationStatus;
	roundId?: string;
	/** Staff pages: every status of the reservations the caller decides (admins: all) */
	moderated?: boolean;
}

export const reservationKeys = {
	all: ["reservations"] as const,
	lists: () => [...reservationKeys.all, "list"] as const,
	list: (params: ReservationFilterParams) =>
		[...reservationKeys.lists(), params] as const,
	myLists: () => [...reservationKeys.all, "my-list"] as const,
	myPast: (limit: number) =>
		[...reservationKeys.all, "my-past", limit] as const,
	myList: (params: ReservationFilterParams) =>
		[...reservationKeys.myLists(), params] as const,
	details: () => [...reservationKeys.all, "detail"] as const,
	detail: (id: string) => [...reservationKeys.details(), id] as const,
};

async function fetchReservations(params: ReservationFilterParams) {
	const { data, error } = await api.GET("/reservations", {
		params: {
			query: {
				start_date: params.startDate,
				end_date: params.endDate,
				resource_id: params.resourceId,
				status: params.status,
				round_id: params.roundId,
				moderated: params.moderated,
			},
		},
	});
	if (error || !data)
		throw new Error(
			i18next.t(
				"varaustenHakuEpaonnistui",
				"Varauksien hakeminen epäonnistui.",
			),
		);
	return data;
}

/** Fetches all active reservations within date/resource filters (Public calendar or Admin dashboard) */
export function useReservations(params: ReservationFilterParams) {
	return useQuery({
		queryKey: reservationKeys.list(params),
		queryFn: () => fetchReservations(params),
		enabled: Boolean(params.startDate && params.endDate),
		staleTime: 1000 * 60 * 5,
	});
}

/**
 * Reservations between `start` and `end` however far apart: the API caps one listing at a
 * year, so longer spans are fetched in parts and merged. A reservation listed in several
 * parts gets the occurrences of all of them. Nothing is fetched without an `end`.
 */
export function useReservationsInChunks({
	start,
	end,
	status,
}: {
	start: Date;
	end: Date | null;
	status?: ReservationStatus;
}) {
	const chunks = end ? splitRange(start, end, MAX_LISTING_DAYS) : [];
	return useQueries({
		queries: chunks.map((chunk) => {
			const params = {
				startDate: chunk.startISO,
				endDate: chunk.endISO,
				status,
				moderated: true,
			};
			return {
				queryKey: reservationKeys.list(params),
				queryFn: () => fetchReservations(params),
				staleTime: 1000 * 60 * 5,
			};
		}),
		combine: (results) => ({
			data: mergeReservations(results.flatMap((r) => r.data ?? [])),
			isLoading: results.some((r) => r.isLoading),
		}),
	});
}

/**
 * Every pending request from now on, however far ahead, that the caller decides (admins: all,
 * moderators: those touching their resources). The approval queue
 * uses this instead of a date period, so no request falls outside the view.
 */
export function usePendingQueue(options?: { enabled?: boolean }) {
	return useQuery({
		queryKey: [...reservationKeys.lists(), "pending-queue"] as const,
		queryFn: async () => {
			const { data, error } = await api.GET("/reservations", {
				params: {
					query: { status: "pending", upcoming: true, moderated: true },
				},
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"varaustenHakuEpaonnistui",
						"Varauksien hakeminen epäonnistui.",
					),
				);
			return data;
		},
		enabled: options?.enabled ?? true,
		staleTime: 1000 * 60 * 5,
	});
}

/** Pending requests whose every occurrence has already ended (admins only) */
export function useEndedPending(options?: { enabled?: boolean }) {
	return useQuery({
		queryKey: [...reservationKeys.lists(), "pending-ended"] as const,
		queryFn: async () => {
			const { data, error } = await api.GET("/reservations", {
				params: {
					query: { status: "pending", ended: true, moderated: true },
				},
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"varaustenHakuEpaonnistui",
						"Varauksien hakeminen epäonnistui.",
					),
				);
			return data;
		},
		enabled: options?.enabled ?? true,
		staleTime: 1000 * 60 * 5,
	});
}

/** Strictly fetches ONLY the authenticated user's own reservations */
export function useMyReservations(
	params: ReservationFilterParams,
	options?: { enabled?: boolean },
) {
	const hasValidDates = Boolean(
		params?.startDate &&
			params?.endDate &&
			params.startDate.trim() !== "" &&
			params.endDate.trim() !== "",
	);

	return useQuery({
		queryKey: reservationKeys.myList(params),
		queryFn: async () => {
			const { data, error } = await api.GET("/reservations/me", {
				params: {
					query: {
						start_date: params.startDate,
						end_date: params.endDate,
						resource_id: params.resourceId || undefined,
						status: params.status || undefined,
						round_id: params.roundId || undefined,
					},
				},
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"omienVaraustenHakuEpaonnistui",
						"Omien varausten hakeminen epäonnistui.",
					),
				);
			return data;
		},
		enabled: hasValidDates && (options?.enabled ?? true),
		staleTime: 1000 * 60 * 5,
	});
}

export function useReservation(id: string) {
	return useQuery({
		queryKey: reservationKeys.detail(id),
		queryFn: async () => {
			const { data, error } = await api.GET("/reservations/{id}", {
				params: { path: { id } },
			});
			if (error || !data)
				throw new Error(
					i18next.t("varaustaEiLoytynyt", "Varauksen tiedot ei löytynyt."),
				);
			return data;
		},
		enabled: Boolean(id),
	});
}

export function useCreateReservation() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async (payload: CreateReservationPayload) => {
			const { data, error } = await api.POST("/reservations", {
				body: payload,
			});

			if (error) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"varauksenLuominenEponnistui",
							"Varauksen luominen epäonnistui.",
						),
					),
				);
			}
			if (!data)
				throw new Error(
					i18next.t(
						"varauksenLuominenEponnistui",
						"Varauksen luominen epäonnistui.",
					),
				);
			return data;
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// A reservation can take up (or free) a reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

export function useUpdateReservation() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async ({
			id,
			payload,
		}: {
			id: string;
			payload: UpdateReservationPayload;
		}) => {
			const { data, error } = await api.PATCH("/reservations/{id}", {
				params: { path: { id } },
				body: payload,
			});
			if (error || !data)
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"varauksenPaivitysEpaonnistui",
							"Varauksen päivitys epäonnistui.",
						),
					),
				);
			return data;
		},
		onSuccess: (updatedReservation) => {
			queryClient.setQueryData(
				reservationKeys.detail(updatedReservation.id),
				updatedReservation,
			);
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// A reservation can take up (or free) a reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

/**
 * Moves occurrences out of a series into a new reservation; resolves to the new reservation.
 * With `changes` the new reservation is edited, and with `cancel` cancelled, in the same step, so
 * a failure leaves the series as it was.
 */
export function useSplitReservation() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async ({
			id,
			...body
		}: { id: string } & components["schemas"]["SplitReservationPayload"]) => {
			const { data, error } = await api.POST("/reservations/{id}/split", {
				params: { path: { id } },
				body,
			});
			if (error || !data)
				throw new Error(
					apiErrorMessage(
						error,
						body.cancel
							? i18next.t(
									"varauksenPeruutusEpaonnistui",
									"Varauksen peruminen epäonnistui.",
								)
							: body.changes
								? i18next.t(
										"varauksenPaivitysEpaonnistui",
										"Varauksen päivitys epäonnistui.",
									)
								: i18next.t(
										"varauksenIrrottaminenSarjastaEpaonnistui",
										"Ajan irrottaminen sarjasta epäonnistui.",
									),
					),
				);
			return data;
		},
		onSuccess: (created) => {
			queryClient.setQueryData(reservationKeys.detail(created.id), created);
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// An edited time can take up (or free) a reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

export function useCancelReservation() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async ({ id, reason }: { id: string; reason?: string }) => {
			const { data, error } = await api.POST("/reservations/{id}/cancel", {
				params: { path: { id } },
				body: { reason: reason?.trim() || null },
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"varauksenPeruutusEpaonnistui",
						"Varauksen peruminen epäonnistui.",
					),
				);
			return data;
		},
		onSuccess: (cancelledReservation) => {
			queryClient.setQueryData(
				reservationKeys.detail(cancelledReservation.id),
				cancelledReservation,
			);
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// Cancelling frees up the reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

export function useDeleteReservation() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async (id: string) => {
			const { error } = await api.DELETE("/reservations/{id}", {
				params: { path: { id } },
			});
			if (error)
				throw new Error(
					i18next.t(
						"varauksenPoistoEpaonnistui",
						"Varauksen poisto epäonnistui.",
					),
				);
			return id;
		},
		onSuccess: (deletedId) => {
			queryClient.removeQueries({
				queryKey: reservationKeys.detail(deletedId),
			});
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// A reservation can take up (or free) a reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

export function useCheckConflicts() {
	return useMutation({
		mutationFn: async ({
			occurrences,
			excludeReservationId,
		}: {
			occurrences: CreateOccurrencePayload[];
			/** Reservation being edited, so it doesn't conflict with itself */
			excludeReservationId?: string;
		}) => {
			const { data, error } = await api.POST("/reservations/check-conflicts", {
				params: { query: { exclude_reservation_id: excludeReservationId } },
				body: occurrences,
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"ristiriitojenTarkistusEpaonnistui",
						"Ristiriitojen tarkistus epäonnistui.",
					),
				);
			return data;
		},
	});
}

export function useBatchImportReservations() {
	const queryClient = useQueryClient();

	return useMutation({
		mutationFn: async (payload: PortableReservationImport[]) => {
			const { data, error } = await api.POST("/reservations/batch-import", {
				body: payload,
			});

			if (error || !data) {
				throw new Error(
					apiErrorMessage(
						error,
						i18next.t(
							"varaustenMassatuontiEpaonnistui",
							"Varausten massatuonti epäonnistui.",
						),
					),
				);
			}

			return data;
		},
		onSuccess: () => {
			queryClient.invalidateQueries({ queryKey: reservationKeys.all });
			// A reservation can take up (or free) a reservable block
			queryClient.invalidateQueries({ queryKey: reservableBlockKeys.all });
		},
	});
}

export function exportReservationsToPortableJson(
	reservations: ReservationWithOccurrences[],
	resourceMap: Map<string, string>,
) {
	const exportData: PortableReservationImport[] = reservations.map((res) => ({
		user_email: res.user_email ?? undefined,
		title: res.title,
		description: res.description ?? undefined,
		message_to_admins: res.message_to_admins ?? undefined,
		admin_notes: res.admin_notes ?? undefined,
		contact_person: res.contact_person ?? undefined,
		contact_email: res.contact_email ?? undefined,
		contact_phone: res.contact_phone ?? undefined,
		rrule: res.rrule ?? undefined,
		status: res.status,
		occurrences: (res.occurrences || []).map((occ) => ({
			resource_name: resourceMap.get(occ.resource_id) || "Tuntematon",
			start_time: occ.start_time,
			end_time: occ.end_time,
		})),
	}));

	const jsonStr = JSON.stringify(exportData, null, 2);
	const blob = new Blob([jsonStr], { type: "application/json" });
	const url = URL.createObjectURL(blob);

	const link = document.createElement("a");
	link.href = url;
	link.download = `reservations-export-${formatYYYYMMDD(new Date())}.json`;
	link.click();
	URL.revokeObjectURL(url);
}

export type PastBooking = components["schemas"]["PastBooking"];

/** The signed-in user's ended bookings, newest first, with their feedback; the first `limit` */
export function usePastBookings(limit: number) {
	return useQuery({
		queryKey: reservationKeys.myPast(limit),
		queryFn: async () => {
			const { data, error } = await api.GET("/reservations/me/past", {
				params: { query: { limit } },
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"omienVaraustenHakuEpaonnistui",
						"Omien varausten hakeminen epäonnistui.",
					),
				);
			return data;
		},
		placeholderData: (previous) => previous,
	});
}
