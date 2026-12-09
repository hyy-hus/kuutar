import { useMemo } from "react";
import { localDayRangeISO } from "#/utils/date";
import {
	type Availability,
	resourceAvailability,
} from "#/utils/resourceAvailability";
import { useIsAdmin } from "./useAuth";
import { useNow } from "./useNow";
import { useReservableBlocks } from "./useReservableBlocks";
import { useReservations } from "./useReservations";
import { useResources } from "./useResorces";
import { useRestrictions } from "./useRestrictions";

/**
 * Where each resource the user can book stands right now, refreshed every minute. Fetches
 * today like the calendar's one-day views do, so the two share their cached data.
 */
export function useResourceAvailability(): {
	availability: Map<string, Availability>;
	now: Date;
	isLoading: boolean;
} {
	const now = useNow();
	const { isAdmin } = useIsAdmin();
	const dayKey = now.toDateString();
	// biome-ignore lint/correctness/useExhaustiveDependencies: the range changes with the day only
	const { startISO, endISO } = useMemo(
		() => localDayRangeISO(now, now),
		[dayKey],
	);

	const { data: resources, isLoading: loadingResources } = useResources();
	const { data: reservations, isLoading: loadingReservations } =
		useReservations({ startDate: startISO, endDate: endISO });
	const { data: restrictions, isLoading: loadingRestrictions } =
		useRestrictions({ start_date: startISO, end_date: endISO });
	const { data: blocks, isLoading: loadingBlocks } = useReservableBlocks({
		start_date: startISO,
		end_date: endISO,
	});

	const availability = useMemo(
		() =>
			resourceAvailability({
				resources: resources ?? [],
				reservations,
				restrictions,
				blocks,
				now,
				isAdmin,
			}),
		[resources, reservations, restrictions, blocks, now, isAdmin],
	);

	return {
		availability,
		now,
		isLoading:
			loadingResources ||
			loadingReservations ||
			loadingRestrictions ||
			loadingBlocks,
	};
}
