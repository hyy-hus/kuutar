import { AlertTriangle, Star, Users, Wrench } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ReservationFeedback } from "#/hooks/useFeedback";
import { useDateFormatter } from "#/utils/date";
import { StatusChip } from "./StatusChip";

/** The rating as a chip, coloured like the survey answers */
export function RatingChip({ rating }: { rating: number }) {
	const { t } = useTranslation();
	return (
		<StatusChip
			variant={rating >= 4 ? "success" : rating === 3 ? "neutral" : "warning"}
			icon={Star}
		>
			{t("arvosanaN", "Arvosana {{rating}}", { rating })}
		</StatusChip>
	);
}

function Field({ label, text }: { label: string; text: string }) {
	return (
		<div className="text-sm">
			<p className="text-xs font-medium text-stone-600 dark:text-stone-400">
				{label}
			</p>
			<p className="whitespace-pre-wrap break-words">{text}</p>
		</div>
	);
}

/** The answer itself, as both the booker and staff see it */
export interface FeedbackAnswerData {
	rating: number;
	attendee_count?: number | null;
	had_issues?: boolean | null;
	issue_description?: string | null;
	issue_resource_ids: string[];
	had_damage?: boolean | null;
	damage_description?: string | null;
	comments?: string | null;
}

export interface FeedbackAnswerFieldsProps {
	answer: FeedbackAnswerData;
	/** The booking's resources, to name where the problems were */
	resources: { id: string; name: string }[];
	/** Shown between the chips and the texts, e.g. when and who */
	meta?: React.ReactNode;
}

/** Rating, problem and damage chips, attendees, then the written answers */
export function FeedbackAnswerFields({
	answer,
	resources,
	meta,
}: FeedbackAnswerFieldsProps) {
	const { t } = useTranslation();
	const names = new Map(resources.map((r) => [r.id, r.name]));
	const issuePlaces = answer.issue_resource_ids
		.map((id) => names.get(id))
		.filter(Boolean)
		.join(", ");

	return (
		<div className="space-y-2">
			<div className="flex flex-wrap items-center gap-2">
				<RatingChip rating={answer.rating} />
				{answer.had_damage && (
					<StatusChip variant="danger" icon={Wrench}>
						{t("jotainRikki", "Jotain rikki")}
					</StatusChip>
				)}
				{answer.had_issues && (
					<StatusChip variant="warning" icon={AlertTriangle}>
						{t("ongelmia", "Ongelmia")}
					</StatusChip>
				)}
				{answer.attendee_count != null && (
					<span className="inline-flex items-center gap-1 text-xs text-stone-700 dark:text-stone-300">
						<Users size={14} aria-hidden="true" />
						{t("osallistujiaCount", "{{count}} osallistujaa", {
							count: answer.attendee_count,
						})}
					</span>
				)}
			</div>
			{meta}
			{answer.damage_description && (
				<Field
					label={t("mikaMeniRikki", "Mikä meni rikki?")}
					text={answer.damage_description}
				/>
			)}
			{(answer.issue_description || issuePlaces) && (
				<Field
					label={
						issuePlaces
							? t("ongelmatPaikassa", "Ongelmat ({{places}})", {
									places: issuePlaces,
								})
							: t("ongelmat", "Ongelmat")
					}
					text={answer.issue_description ?? "–"}
				/>
			)}
			{answer.comments && (
				<Field
					label={t("muutaPalautetta", "Muuta palautetta")}
					text={answer.comments}
				/>
			)}
		</div>
	);
}

export interface BookingFeedbackAnswerProps {
	item: ReservationFeedback;
	/** Show the booking's title (left out where the page is already about the booking) */
	showTitle?: boolean;
}

/**
 * What a booker said about one booking, with when and who, and the staff notes. Staff see it
 * on the feedback page and on the reservation page.
 */
export function BookingFeedbackAnswer({
	item,
	showTitle = true,
}: BookingFeedbackAnswerProps) {
	const { t } = useTranslation();
	const { formatRange, formatWeekdayShort } = useDateFormatter();

	return (
		<div className="space-y-2">
			<FeedbackAnswerFields
				answer={item}
				resources={item.resources}
				meta={
					<p className="text-xs text-stone-600 dark:text-stone-400">
						{showTitle && (
							<span className="font-medium text-stone-900 dark:text-stone-100">
								{item.title}
								{" · "}
							</span>
						)}
						{formatWeekdayShort(item.start_time)}{" "}
						{formatRange(item.start_time, item.end_time)}
						{item.resources.length > 0 &&
							` · ${item.resources.map((r) => r.name).join(", ")}`}
						{" · "}
						{item.user_name || t("poistettuKayttaja", "Poistettu käyttäjä")}
					</p>
				}
			/>
			{item.admin_notes && (
				<Field
					label={t("yllapidonMuistiinpanot", "Ylläpidon muistiinpanot")}
					text={item.admin_notes}
				/>
			)}
		</div>
	);
}
