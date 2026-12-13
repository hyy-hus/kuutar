import { CheckCircle2, Loader2, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	useAnswerSurvey,
	useDismissSurvey,
	useSurveyPrompt,
} from "#/hooks/useFeedback";
import { Button } from "./Button";
import { RatingInput } from "./RatingInput";
import { Textarea } from "./Textarea";

const MAX_TEXT_LENGTH = 5000;

export interface SurveyAnswerInput {
	rating: number;
	feedback: string | null;
	suggestions: string | null;
}

export interface SurveyCardProps {
	/** Rejects with an Error whose message is shown */
	onSubmit: (answer: SurveyAnswerInput) => Promise<void>;
	/** Closing the card without answering; the user is not asked again for a while */
	onDismiss: () => void;
}

/**
 * The satisfaction survey on the home page: a compact card with a 1–5 rating that opens up
 * for optional written feedback once a rating is picked.
 */
export function SurveyCard({ onSubmit, onDismiss }: SurveyCardProps) {
	const { t } = useTranslation();
	const [rating, setRating] = useState<number | null>(null);
	const [feedback, setFeedback] = useState("");
	const [suggestions, setSuggestions] = useState("");
	const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
	const [error, setError] = useState<string | null>(null);
	const ids = { title: useId(), feedback: useId(), suggestions: useId() };
	const question = t(
		"mitaMieltaKuutarista",
		"Mitä mieltä olet varausjärjestelmästä?",
	);

	const handleSubmit = async (e: React.FormEvent) => {
		e.preventDefault();
		if (rating === null) return;
		setState("sending");
		setError(null);
		try {
			await onSubmit({
				rating,
				feedback: feedback.trim() || null,
				suggestions: suggestions.trim() || null,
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
				<div className="space-y-0.5">
					<h2 id={ids.title} className="text-lg font-semibold">
						{question}
					</h2>
					{state !== "sent" && (
						<p className="text-sm text-stone-600 dark:text-stone-400">
							{t(
								"kyselyKuvaus",
								"Vastaaminen vie hetken. Palautteesi auttaa kehittämään palvelua.",
							)}
						</p>
					)}
				</div>
				{state !== "sent" && (
					<Button
						variant="ghost"
						size="iconSm"
						aria-label={t("eiNytKiitos", "Ei nyt, kiitos")}
						title={t("eiNytKiitos", "Ei nyt, kiitos")}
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
					<span>{t("kiitosPalautteesta", "Kiitos palautteestasi!")}</span>
				</output>
			) : (
				<form onSubmit={handleSubmit} className="space-y-3">
					<RatingInput
						value={rating}
						onChange={setRating}
						label={question}
						disabled={state === "sending"}
					/>
					{rating !== null && (
						<>
							<div className="grid grid-cols-1 gap-3 md:grid-cols-2">
								<div className="space-y-1">
									<label htmlFor={ids.feedback} className="text-sm font-medium">
										{t("palautettaValinnainen", "Palautetta (valinnainen)")}
									</label>
									<Textarea
										id={ids.feedback}
										value={feedback}
										onChange={(e) => setFeedback(e.target.value)}
										maxLength={MAX_TEXT_LENGTH}
										rows={3}
										placeholder={t(
											"palautettaPlaceholder",
											"Mikä toimii, mikä ei?",
										)}
									/>
								</div>
								<div className="space-y-1">
									<label
										htmlFor={ids.suggestions}
										className="text-sm font-medium"
									>
										{t(
											"toiveetValinnainen",
											"Toiveita muutoksista tai uusista ominaisuuksista (valinnainen)",
										)}
									</label>
									<Textarea
										id={ids.suggestions}
										value={suggestions}
										onChange={(e) => setSuggestions(e.target.value)}
										maxLength={MAX_TEXT_LENGTH}
										rows={3}
									/>
								</div>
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
								<Button type="submit" size="sm" disabled={state === "sending"}>
									{state === "sending" && (
										<Loader2 className="animate-spin" size={14} />
									)}
									{t("lahetaVastaus", "Lähetä vastaus")}
								</Button>
							</div>
						</>
					)}
				</form>
			)}
		</section>
	);
}

/** `SurveyCard` for the signed-in user, shown only when the server says to ask them */
export function SurveyPromptCard() {
	const { data: show } = useSurveyPrompt({ enabled: true });
	const answer = useAnswerSurvey();
	const dismiss = useDismissSurvey();
	// Stays up after answering so the thanks can be read; gone on the next visit
	const [answered, setAnswered] = useState(false);
	if (!show && !answered) return null;
	return (
		<SurveyCard
			onSubmit={async (a) => {
				await answer.mutateAsync(a);
				setAnswered(true);
			}}
			onDismiss={() => dismiss.mutate()}
		/>
	);
}
