import { keepPreviousData, useQuery } from "@tanstack/react-query";
import i18next from "i18next";
import { api } from "#/api/client";
import type { components } from "#/api/schema";
import { useDebouncedValue } from "./useDebouncedValue";

export type Person = components["schemas"]["Person"];

/** The API answers searches of at least this many characters */
export const MIN_PERSON_QUERY = 2;

export const peopleKeys = {
	all: ["people"] as const,
	search: (q: string) => [...peopleKeys.all, "search", q] as const,
	person: (id: string) => [...peopleKeys.all, "person", id] as const,
	reservations: (id: string) =>
		[...peopleKeys.all, "person", id, "reservations"] as const,
};

/**
 * People with bookings the user can see, by name; debounced while typing. Only for
 * signed-in users: pass `enabled: false` for guests.
 */
export function usePeopleSearch(query: string, enabled = true) {
	const q = useDebouncedValue(query.trim());
	const active = enabled && q.length >= MIN_PERSON_QUERY;
	const result = useQuery({
		queryKey: peopleKeys.search(q),
		queryFn: async () => {
			const { data, error } = await api.GET("/people", {
				params: { query: { q } },
			});
			if (error || !data) throw new Error("people search failed");
			return data;
		},
		enabled: active,
		staleTime: 1000 * 60,
		placeholderData: keepPreviousData,
	});
	return {
		people: active ? (result.data ?? []) : [],
		// Still typing, or waiting for the answer
		isLoading:
			enabled &&
			query.trim().length >= MIN_PERSON_QUERY &&
			(q !== query.trim() || result.isFetching),
	};
}

export function usePerson(id: string | undefined) {
	return useQuery({
		queryKey: peopleKeys.person(id ?? ""),
		queryFn: async () => {
			const { data, error } = await api.GET("/people/{id}", {
				params: { path: { id: id ?? "" } },
			});
			if (error || !data)
				throw new Error(
					i18next.t("henkiloaEiLoytynyt", "Henkilöä ei löytynyt."),
				);
			return data;
		},
		enabled: Boolean(id),
		staleTime: 1000 * 60 * 5,
		retry: false,
	});
}

/** The person's upcoming bookings that the user can see in the calendar, soonest first */
export function usePersonReservations(id: string) {
	return useQuery({
		queryKey: peopleKeys.reservations(id),
		queryFn: async () => {
			const { data, error } = await api.GET("/people/{id}/reservations", {
				params: { path: { id } },
			});
			if (error || !data)
				throw new Error(
					i18next.t(
						"virheLadattaessaVaraustietoja",
						"Virhe ladattaessa varaustietoja.",
					),
				);
			return data;
		},
	});
}
