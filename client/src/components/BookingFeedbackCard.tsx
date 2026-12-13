import { CheckCircle2, Loader2, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	type FeedbackRequest,
	type ReservationFeedbackAnswer,
	useAnswerFeedbackRequest,
	useDismissFeedbackRequest,
	useFeedbackRequests,
} from "#/hooks/useFeedback";
import { cn } from "#/utils/cn";
import { useDateFormatter } from "#/utils/date";
import { Button } from "./Button";
import { Input } from "./Input";
import { RatingInput } from "./RatingInput";
import { Textarea } from "./Textarea";

const MAX_TEXT_LENGTH = 5000;
/** How many cards the home page shows before "show all" */
const SHOWN_AT_FIRST = 3;

interface YesNoInputProps {
	label: string;
	value: boolean | null;
	onChange: (value: boolean) => void;
}

/** A yes/no question as two radio buttons that look like a segmented control */
function YesNoInput({ label, value, onChange }: YesNoInputProps) {
	const { t } = useTranslation();
	const name = useId();
	const options = [
		{ value: true, label: t("kylla", "Kyllä") },
		{ value: false, label: t("ei", "Ei") },
	];
	return (
		<fieldset className="min-w-0 space-y-1">
			<legend className="text-sm font-medium">{label}</legend>
			<div className="inline-flex h-8 overflow-hidden rounded-md border border-stone-400 dark:border-stone-600">
				{options.map((option) => {
					const checked = value === option.value;
					return (
						<label
							key={option.label}
							className={cn(
								"relative inline-flex cursor-pointer items-center px-4 text-xs font-medium has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-accent",
								"not-first:border-l not-first:border-stone-400 dark:not-first:border-stone-600",
								checked
									? "bg-stone-900 text-stone-50 dark:bg-stone-200 dark:text-stone-900"
									: "text-stone-800 hover:bg-stone-200 dark:text-stone-200 dark:hover:bg-stone-800",
							)}
						>
							<input
								type="radio"
								name={name}
								checked={checked}
								onChange={() => onChange(option.value)}
								className="absolute inset-0 cursor-pointer opacity-0"
							/>
							{option.label}
						</label>
					);
				})}
			</div>
		</fieldset>
	);
}

export interface BookingFeedbackCardProps {
	request: FeedbackRequest;
	/** Rejects with an Error whose message is shown */
	onSubmit: (answer: ReservationFeedbackAnswer) => Promise<void>;
	/** Hides the card without answering; leave out where it cannot be hidden */
	onDismiss?: () => void;
}

/**
 * "How did your booking go?": a compact card with a 1–5 rating that opens up for the number
 * of people, problems with the space or equipment, damage and comments once a rating is
 * picked. Used on the home page and on the booking page the request email links to.
 */
export function BookingFeedbackCard({
	request,
	onSubmit,
	onDismiss,
}: BookingFeedbackCardProps) {
	const { t } = useTranslation();
	const { formatRange, formatWeekdayShort } = useDateFormatter();
	const [rating, setRating] = useState<number | null>(null);
	const [attendees, setAttendees] = useState("");
	const [hadIssues, setHadIssues] = useState<boolean | null>(null);
	const [issueText, setIssueText] = useState("");
	const [issueResources, setIssueResources] = useState<string[]>([]);
	const [hadDamage, setHadDamage] = useState<boolean | null>(null);
	const [damageText, setDamageText] = useState("");
	const [comments, setComments] = useState("");
	const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
	const [error, setError] = useState<string | null>(null);
	const ids = {
		title: useId(),
		attendees: useId(),
		issue: useId(),
		damage: useId(),
		comments: useId(),
	};

	const when = `${formatWeekdayShort(request.start_time)} ${formatRange(request.start_time, request.end_time)}`;
	const places = request.resources.map((r) => r.name).join(", ");
	const question = t("mitenVarausMeni", "Miten varaus {{title}} meni?", {
		title: request.title,
	});
	const attendeeCount = attendees.trim() === "" ? null : Number(attendees);
	const attendeesValid =
		attendeeCount === null ||
		(Number.isInteger(attendeeCount) &&
			attendeeCount >= 0 &&
			attendeeCount <= 100000);

	const handleSubmit = async (e: React.FormEvent) => {
		e.preventDefault();
		if (rating === null || !attendeesValid) return;
		setState("sending");
		setError(null);
		try {
			await onSubmit({
				rating,
				attendee_count: attendeeCount,
				had_issues: hadIssues,
				issue_description: hadIssues ? issueText.trim() || null : null,
				issue_resource_ids: hadIssues ? issueResources : [],
				had_damage: hadDamage,
				damage_description: hadDamage ? damageText.trim() || null : null,
				comments: comments.trim() || null,
			});
			setState("sent");
		} catch (err) {
			setState("idle");
			setError((err as Error).message);
		}
	};

	return (
		<section
			aria-labelledby={ids.title}
			className="space-y-3 rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900"
		>
			<div className="flex items-start justify-between gap-2">
				<div className="min-w-0 space-y-0.5">
					<h2 id={ids.title} className="text-lg font-semibold break-words">
						{question}
					</h2>
					<p className="text-sm text-stone-600 dark:text-stone-400">
						{when}
						{places && ` · ${places}`}
					</p>
				</div>
				{onDismiss && state !== "sent" && (
					<Button
						variant="ghost"
						size="iconSm"
						aria-label={t("ohitaPalaute", "Ohita, en anna palautetta")}
						title={t("ohitaPalaute", "Ohita, en anna palautetta")}
						onClick={onDismiss}
						disabled={state === "sending"}
					>
						<X size={16} />
					</Button>
				)}
			</div>

			{state === "sent" ? (
				<output className="flex items-start gap-2 text-sm">
					<CheckCircle2
						size={18}
						className="mt-0.5 shrink-0 text-status-success-ink"
						aria-hidden="true"
					/>
					<span>
						{hadIssues || hadDamage
							? t(
									"kiitosPalautteestaOngelmat",
									"Kiitos! Ylläpito näkee ilmoittamasi ongelmat.",
								)
							: t("kiitosPalautteesta", "Kiitos palautteestasi!")}
					</span>
				</output>
			) : (
				<form onSubmit={handleSubmit} className="space-y-4">
					<RatingInput
						value={rating}
						onChange={setRating}
						label={question}
						disabled={state === "sending"}
					/>
					{rating !== null && (
						<fieldset disabled={state === "sending"} className="space-y-4">
							<div className="max-w-48 space-y-1">
								<label htmlFor={ids.attendees} className="text-sm font-medium">
									{t("montakoOsallistujaa", "Montako osallistujaa oli?")}
								</label>
								<Input
									id={ids.attendees}
									type="number"
									inputMode="numeric"
									min={0}
									max={100000}
									step={1}
									value={attendees}
									onChange={(e) => setAttendees(e.target.value)}
									aria-invalid={!attendeesValid || undefined}
								/>
							</div>

							<div className="space-y-2">
								<YesNoInput
									label={t(
										"olikoOngelmia",
										"Oliko tilassa tai välineissä ongelmia?",
									)}
									value={hadIssues}
									onChange={setHadIssues}
								/>
								{hadIssues && (
									<div className="space-y-2">
										{request.resources.length > 1 && (
											<fieldset className="space-y-1">
												<legend className="text-sm font-medium">
													{t("missaTilassa", "Missä?")}
												</legend>
												<div className="flex flex-wrap gap-x-4 gap-y-1">
													{request.resources.map((resource) => (
														<label
															key={resource.id}
															className="flex items-center gap-2 text-sm"
														>
															<input
																type="checkbox"
																checked={issueResources.includes(resource.id)}
																onChange={(e) =>
																	setIssueResources((ids) =>
																		e.target.checked
																			? [...ids, resource.id]
																			: ids.filter((id) => id !== resource.id),
																	)
																}
																className="h-4 w-4 cursor-pointer accent-purple-600"
															/>
															{resource.name}
														</label>
													))}
												</div>
											</fieldset>
										)}
										<div className="space-y-1">
											<label
												htmlFor={ids.issue}
												className="text-sm font-medium"
											>
												{t("mitaOngelmia", "Mitä ongelmia?")}
											</label>
											<Textarea
												id={ids.issue}
												value={issueText}
												onChange={(e) => setIssueText(e.target.value)}
												maxLength={MAX_TEXT_LENGTH}
												rows={2}
											/>
										</div>
									</div>
								)}
							</div>

							<div className="space-y-2">
								<YesNoInput
									label={t("menikoJotainRikki", "Menikö jotain rikki?")}
									value={hadDamage}
									onChange={setHadDamage}
								/>
								{hadDamage && (
									<div className="space-y-1">
										<label htmlFor={ids.damage} className="text-sm font-medium">
											{t("mikaMeniRikki", "Mikä meni rikki?")}
										</label>
										<Textarea
											id={ids.damage}
											value={damageText}
											onChange={(e) => setDamageText(e.target.value)}
											maxLength={MAX_TEXT_LENGTH}
											rows={2}
										/>
									</div>
								)}
							</div>

							<div className="space-y-1">
								<label htmlFor={ids.comments} className="text-sm font-medium">
									{t(
										"muutaPalautettaValinnainen",
										"Muuta palautetta (valinnainen)",
									)}
								</label>
								<Textarea
									id={ids.comments}
									value={comments}
									onChange={(e) => setComments(e.target.value)}
									maxLength={MAX_TEXT_LENGTH}
									rows={2}
								/>
							</div>

							{error && (
								<p
									role="alert"
									className="text-xs text-red-600 dark:text-red-400"
								>
									{error}
								</p>
							)}
							<div className="flex justify-end">
								<Button
									type="submit"
									size="sm"
									disabled={state === "sending" || !attendeesValid}
								>
									{state === "sending" && (
										<Loader2 className="animate-spin" size={14} />
									)}
									{t("lahetaVastaus", "Lähetä vastaus")}
								</Button>
							</div>
						</fieldset>
					)}
				</form>
			)}
		</section>
	);
}

/** Home page: a card for each of the signed-in user's bookings that wait for feedback */
export function BookingFeedbackCards() {
	const { t } = useTranslation();
	const { data: requests = [] } = useFeedbackRequests({ enabled: true });
	const answer = useAnswerFeedbackRequest();
	const dismiss = useDismissFeedbackRequest();
	const [showAll, setShowAll] = useState(false);
	if (requests.length === 0) return null;
	const shown = showAll ? requests : requests.slice(0, SHOWN_AT_FIRST);
	const hidden = requests.length - shown.length;
	return (
		<div className="space-y-3">
			{shown.map((request) => (
				<BookingFeedbackCard
					key={request.id}
					request={request}
					onSubmit={(a) => answer.mutateAsync({ id: request.id, answer: a })}
					onDismiss={() => dismiss.mutate(request.id)}
				/>
			))}
			{hidden > 0 && (
				<Button variant="outline" size="sm" onClick={() => setShowAll(true)}>
					{t("naytaPalautepyynnot", "Näytä {{count}} muuta varausta", {
						count: hidden,
					})}
				</Button>
			)}
		</div>
	);
}
