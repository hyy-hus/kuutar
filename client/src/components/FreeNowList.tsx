import { Link } from "@tanstack/react-router";
import { CalendarX, ChevronRight } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatYYYYMMDD } from "#/utils/date";
import {
	type Availability,
	type AvailabilityResource,
	bookNowSlot,
} from "#/utils/resourceAvailability";
import { getResourceHex } from "#/utils/resourceColors";
import { useAvailabilityText } from "./AvailabilityChip";
import { Button } from "./Button";
import { EmptyState } from "./EmptyState";

export type FreeNowResource = AvailabilityResource & {
	name: string;
	color?: string | null;
};

/** Rows shown at most; the rest are a click away in the calendar */
const MAX_ROWS = 8;

interface FreeNowListProps {
	/** Resources in display order */
	resources: FreeNowResource[];
	/** From `resourceAvailability`: only resources the user can book are in it */
	availability: Map<string, Availability>;
	now: Date;
}

/**
 * The resources that are free right now, each with how long it stays free and a button that
 * opens the booking form for it, plus how many others are taken.
 */
export function FreeNowList({
	resources,
	availability,
	now,
}: FreeNowListProps) {
	const { t } = useTranslation();
	const describe = useAvailabilityText();
	const today = formatYYYYMMDD(now);

	const bookable = resources.filter((r) => availability.has(r.id));
	const free = bookable.filter((r) => {
		const kind = availability.get(r.id)?.kind;
		return kind === "free" || kind === "freeBlock";
	});
	const takenCount = bookable.length - free.length;

	const calendarLink = (resourceIds: string[]) => ({
		to: "/calendar" as const,
		search: {
			view: "resources" as const,
			start: today,
			resources: resourceIds,
		},
	});

	return (
		<div className="space-y-2">
			{free.length === 0 ? (
				<EmptyState
					icon={CalendarX}
					title={t(
						"mikaanResurssiEiVapaana",
						"Mikään resurssi ei ole juuri nyt vapaana.",
					)}
				/>
			) : (
				<ul className="space-y-2">
					{free.slice(0, MAX_ROWS).map((resource) => {
						const state = availability.get(resource.id) as Availability;
						const slot = bookNowSlot(resource, state, now);
						return (
							<li
								key={resource.id}
								className="flex items-center gap-3 rounded-md border border-line-subtle bg-surface-raised p-3"
							>
								<span
									aria-hidden="true"
									className="size-2.5 shrink-0 rounded-full"
									style={{ backgroundColor: getResourceHex(resource.color) }}
								/>
								<div className="min-w-0 flex-1">
									<Link
										{...calendarLink([resource.id])}
										className="focus-ring block truncate rounded-sm text-sm font-bold text-stone-900 hover:underline dark:text-stone-100"
									>
										{resource.name}
									</Link>
									<p className="text-xs tabular-nums text-stone-600 dark:text-stone-400">
										{describe(state, now)}
									</p>
								</div>
								{slot && (
									<Button variant="outline" size="sm" asChild>
										<Link
											to="/reservations/create"
											search={{ ...slot, resource_ids: [resource.id] }}
											aria-label={`${t("varaaNyt", "Varaa nyt")}: ${resource.name}`}
										>
											{t("varaaNyt", "Varaa nyt")}
										</Link>
									</Button>
								)}
							</li>
						);
					})}
				</ul>
			)}

			{(takenCount > 0 || free.length > MAX_ROWS) && (
				<div className="flex items-center justify-between gap-2 text-xs text-stone-600 dark:text-stone-400">
					<span>
						{takenCount > 0 &&
							t("varattunaJuuriNyt", "{{count}} varattuna juuri nyt", {
								count: takenCount,
							})}
					</span>
					<Button variant="ghost" size="sm" asChild>
						<Link {...calendarLink(bookable.map((r) => r.id))}>
							<span>{t("naytaKalenterissa", "Näytä kalenterissa")}</span>
							<ChevronRight size={14} />
						</Link>
					</Button>
				</div>
			)}
		</div>
	);
}
