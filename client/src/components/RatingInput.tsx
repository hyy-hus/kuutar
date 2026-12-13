import { useId } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "#/utils/cn";

export interface RatingInputProps {
	/** 1–5, or null before the user has picked */
	value: number | null;
	onChange: (value: number) => void;
	/** Accessible name of the group, e.g. the question */
	label: string;
	/** Words at the ends of the scale; default "Huono" and "Erinomainen" */
	lowLabel?: string;
	highLabel?: string;
	disabled?: boolean;
}

/**
 * A 1–5 rating as a row of five numbered buttons with words at both ends. Native radio
 * buttons underneath, so arrow keys move between them and the choice is announced.
 */
export function RatingInput({
	value,
	onChange,
	label,
	lowLabel,
	highLabel,
	disabled,
}: RatingInputProps) {
	const { t } = useTranslation();
	const name = useId();
	const low = lowLabel ?? t("huono", "Huono");
	const high = highLabel ?? t("erinomainen", "Erinomainen");

	return (
		<fieldset disabled={disabled} className="min-w-0 space-y-1">
			<legend className="sr-only">{label}</legend>
			<div className="flex gap-1.5">
				{[1, 2, 3, 4, 5].map((n) => {
					const checked = value === n;
					return (
						<label
							key={n}
							className={cn(
								"relative flex size-10 cursor-pointer items-center justify-center rounded-md border text-sm font-semibold transition-colors",
								"has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-purple-500",
								checked
									? "border-stone-900 bg-stone-900 text-stone-50 dark:border-stone-100 dark:bg-stone-100 dark:text-stone-900"
									: "border-stone-400 bg-white text-stone-800 hover:border-stone-600 hover:bg-stone-100 dark:border-stone-600 dark:bg-stone-950 dark:text-stone-200 dark:hover:bg-stone-800",
								disabled && "cursor-not-allowed opacity-50",
							)}
						>
							<input
								type="radio"
								name={name}
								value={n}
								checked={checked}
								onChange={() => onChange(n)}
								// Transparent over the whole box, so it takes the clicks and focus
								className="absolute inset-0 cursor-pointer opacity-0 disabled:cursor-not-allowed"
								aria-label={
									n === 1 ? `1 – ${low}` : n === 5 ? `5 – ${high}` : String(n)
								}
							/>
							<span aria-hidden="true">{n}</span>
						</label>
					);
				})}
			</div>
			<div
				aria-hidden="true"
				className="flex w-[14.5rem] justify-between text-xs text-stone-600 dark:text-stone-400"
			>
				<span>{low}</span>
				<span>{high}</span>
			</div>
		</fieldset>
	);
}
