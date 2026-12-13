import { Link } from "@tanstack/react-router";
import { ChevronDown, Loader2, MessageSquarePlus } from "lucide-react";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type {
	FeedbackRequest,
	ReservationFeedbackAnswer,
} from "#/hooks/useFeedback";
import type { PastBooking } from "#/hooks/useReservations";
import { cn } from "#/utils/cn";
import { useDateFormatter } from "#/utils/date";
import { FeedbackAnswerFields, RatingChip } from "./BookingFeedbackAnswer";
import { BookingFeedbackCard } from "./BookingFeedbackCard";
import { Button } from "./Button";
import { StatusChip } from "./StatusChip";

export interface PastBookingRowProps {
	booking: PastBooking;
	/** The feedback form or the user's own answer is shown */
	expanded: boolean;
	onToggle: () => void;
	/** The feedback request, once loaded for the expanded row */
	request?: FeedbackRequest;
	/** Rejects with an Error whose message is shown */
	onSubmit: (answer: ReservationFeedbackAnswer) => Promise<void>;
}

/**
 * One ended booking in "Omat varaukset → Menneet": what, when and where, and its feedback.
 * An open or skipped request can be answered here; an answered one shows the answer.
 */
export function PastBookingRow({
	booking,
	expanded,
	onToggle,
	request,
	onSubmit,
}: PastBookingRowProps) {
	const { t } = useTranslation();
	const { formatRange, formatWeekdayShort } = useDateFormatter();
	const panelId = useId();
	const feedback = booking.feedback;
	const answered = feedback?.state === "answered";
	const canAnswer = feedback && !answered;

	return (
		<li className="space-y-3 px-4 py-3">
			<div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:gap-3">
				<div className="min-w-0 flex-1 space-y-0.5">
					<Link
						to="/reservations/$id"
						params={{ id: booking.reservation_id }}
						className="font-medium break-words text-stone-900 hover:underline dark:text-stone-100"
					>
						{booking.title}
					</Link>
					<p className="text-sm text-stone-600 tabular-nums dark:text-stone-400">
						{formatWeekdayShort(booking.start_time)}{" "}
						{formatRange(booking.start_time, booking.end_time)}
						{booking.resources.length > 0 &&
							` · ${booking.resources.map((r) => r.name).join(", ")}`}
					</p>
				</div>
				<div className="flex flex-wrap items-center gap-2">
					{answered && feedback.rating != null && (
						<RatingChip rating={feedback.rating} />
					)}
					{feedback?.state === "open" && (
						<StatusChip variant="warning">
							{t("odottaaPalautetta", "Odottaa palautetta")}
						</StatusChip>
					)}
					{feedback && (
						<Button
							variant={canAnswer && !expanded ? "default" : "outline"}
							size="sm"
							aria-expanded={expanded}
							aria-controls={panelId}
							onClick={onToggle}
						>
							{canAnswer ? (
								<MessageSquarePlus size={14} aria-hidden="true" />
							) : (
								<ChevronDown
									size={14}
									aria-hidden="true"
									className={cn(
										"transition-transform",
										expanded && "rotate-180",
									)}
								/>
							)}
							{canAnswer
								? t("annaPalaute", "Anna palaute")
								: t("naytaVastauksesi", "Näytä vastauksesi")}
						</Button>
					)}
				</div>
			</div>
			{expanded && (
				<div id={panelId}>
					{!request ? (
						<Loader2 className="animate-spin text-stone-500" size={18} />
					) : request.answer ? (
						<div className="rounded-md border border-stone-300 p-3 dark:border-stone-700">
							<FeedbackAnswerFields
								answer={request.answer}
								resources={request.resources}
							/>
						</div>
					) : (
						<BookingFeedbackCard request={request} onSubmit={onSubmit} />
					)}
				</div>
			)}
		</li>
	);
}
