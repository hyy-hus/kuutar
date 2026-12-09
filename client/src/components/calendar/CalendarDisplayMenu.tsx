// src/components/calendar/CalendarDisplayMenu.tsx

import { ChevronDown, SlidersHorizontal } from "lucide-react";
import { Popover } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { SegmentedControl } from "#/components/SegmentedControl";
import type { CalendarGroupBy } from "#/utils/calendarUtils";
import { cn } from "#/utils/cn";

/** Height of one hour row in rem, from most compact to roomiest */
export const HOUR_HEIGHTS = [3, 5, 7] as const;
export type HourHeight = (typeof HOUR_HEIGHTS)[number];

interface CalendarDisplayMenuProps {
	hourHeight: HourHeight;
	onHourHeightChange: (next: HourHeight) => void;
	/** The order of overlapping bookings; leave out where it doesn't apply (one resource per lane) */
	groupBy?: CalendarGroupBy;
	onGroupByChange?: (next: CalendarGroupBy) => void;
	/** Whether the panel starts open */
	defaultOpen?: boolean;
}

/**
 * The hour views' display settings behind one "Näkymä" button: how tall the hour rows are and
 * how overlapping bookings are placed side by side. Each choice is labelled in the panel.
 */
export function CalendarDisplayMenu({
	hourHeight,
	onHourHeightChange,
	groupBy,
	onGroupByChange,
	defaultOpen = false,
}: CalendarDisplayMenuProps) {
	const { t } = useTranslation();
	const [open, setOpen] = useState(defaultOpen);

	const heightNames: Record<HourHeight, string> = {
		3: t("tiivis", "Tiivis"),
		5: t("normaali", "Normaali"),
		7: t("vlj", "Väljä"),
	};

	return (
		<Popover.Root open={open} onOpenChange={setOpen}>
			<Popover.Trigger asChild>
				<Button
					variant="outline"
					size="sm"
					className="gap-1.5"
					aria-label={t("nakymanAsetukset", "Näkymän asetukset")}
				>
					<SlidersHorizontal size={16} aria-hidden="true" />
					<span className="hidden sm:inline">{t("nkym", "Näkymä")}</span>
					<ChevronDown
						size={16}
						aria-hidden="true"
						className={cn(
							"shrink-0 transition-transform",
							open && "rotate-180",
						)}
					/>
				</Button>
			</Popover.Trigger>
			<Popover.Portal>
				<Popover.Content
					align="start"
					sideOffset={6}
					collisionPadding={16}
					className="z-50 w-80 max-w-[calc(100vw-2rem)] space-y-4 rounded-md border border-line-strong bg-surface-raised p-3 text-ink focus:outline-none"
				>
					<div className="space-y-1.5">
						<p className="text-xs font-semibold">
							{t("tuntirivinKorkeus", "Tuntirivin korkeus")}
						</p>
						<SegmentedControl
							aria-label={t("tuntirivinKorkeus", "Tuntirivin korkeus")}
							value={String(hourHeight)}
							onChange={(next) =>
								onHourHeightChange(Number(next) as HourHeight)
							}
							options={HOUR_HEIGHTS.map((h) => ({
								value: String(h),
								label: heightNames[h],
							}))}
						/>
					</div>

					{groupBy && onGroupByChange && (
						<div className="space-y-1.5">
							<p className="text-xs font-semibold">
								{t(
									"paallekkaistenVaraustenJarjestys",
									"Päällekkäiset varaukset rinnakkain",
								)}
							</p>
							<SegmentedControl
								aria-label={t(
									"paallekkaistenVaraustenJarjestys",
									"Päällekkäiset varaukset rinnakkain",
								)}
								value={groupBy}
								onChange={onGroupByChange}
								options={[
									{
										value: "resource",
										label: t("resurssinMukaan", "Resurssin mukaan"),
									},
									{
										value: "booker",
										label: t("varaajanMukaan", "Varaajan mukaan"),
									},
									{ value: "time", label: t("ajanMukaan", "Ajan mukaan") },
								]}
							/>
							<p className="text-xs text-stone-600 dark:text-stone-400">
								{t(
									"paallekkaistenVaraustenJarjestysOhje",
									"Saman resurssin tai saman varaajan varaukset pysyvät vierekkäin.",
								)}
							</p>
						</div>
					)}
				</Popover.Content>
			</Popover.Portal>
		</Popover.Root>
	);
}
