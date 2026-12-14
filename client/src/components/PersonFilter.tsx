import { Loader2, UserRound, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { MIN_PERSON_QUERY, usePeopleSearch } from "#/hooks/usePeople";
import { cn } from "#/utils/cn";
import { Input } from "./Input";

export interface PersonFilterProps {
	/** The chosen person's id; none shows everyone's bookings */
	personId?: string;
	/** Their name, once known */
	personName?: string;
	onChange: (personId: string | undefined) => void;
	className?: string;
}

/**
 * The Varaaja section of the calendar's filter menu: a name search, or the chosen person with
 * a button that shows everyone's bookings again. For signed-in users only (the search needs it).
 */
export function PersonFilter({
	personId,
	personName,
	onChange,
	className,
}: PersonFilterProps) {
	const { t } = useTranslation();
	const [query, setQuery] = useState("");
	const { people, isLoading } = usePeopleSearch(query, !personId);
	const inputId = useId();
	const short = query.trim().length < MIN_PERSON_QUERY;

	return (
		<section className={cn("space-y-2", className)}>
			<label
				htmlFor={personId ? undefined : inputId}
				className="block text-xs font-medium text-stone-600 dark:text-stone-400"
			>
				{t("varaaja", "Varaaja")}
			</label>
			{personId ? (
				<div className="flex items-center gap-2">
					<span className="inline-flex min-w-0 items-center gap-1.5 rounded-sm bg-stone-200 px-2 py-1 text-sm font-medium dark:bg-stone-800">
						<UserRound size={14} aria-hidden="true" className="shrink-0" />
						<span className="truncate">{personName ?? "…"}</span>
					</span>
					<button
						type="button"
						onClick={() => onChange(undefined)}
						className="focus-ring inline-flex items-center gap-1 rounded-sm px-1.5 py-0.5 text-xs font-medium text-accent underline-offset-2 hover:underline"
					>
						<X size={12} aria-hidden="true" />
						{t("naytaKaikkienVaraukset", "Näytä kaikkien varaukset")}
					</button>
				</div>
			) : (
				<>
					<Input
						id={inputId}
						size="sm"
						autoComplete="off"
						className="max-w-xs"
						placeholder={t("haeNimella", "Hae nimellä")}
						value={query}
						onChange={(e) => setQuery(e.target.value)}
					/>
					{!short && (
						<div aria-live="polite">
							{isLoading && people.length === 0 ? (
								<Loader2
									size={14}
									className="animate-spin text-ink-muted"
									aria-hidden="true"
								/>
							) : people.length === 0 ? (
								<p className="text-xs text-ink-muted">
									{t(
										"eiHenkiloita",
										"Ei henkilöitä, joilla olisi näkyviä varauksia.",
									)}
								</p>
							) : (
								<ul className="flex flex-wrap gap-1.5">
									{people.map((person) => (
										<li key={person.id}>
											<button
												type="button"
												className="focus-ring inline-flex items-center gap-1.5 rounded-sm border border-stone-300 px-2 py-1 text-xs font-medium hover:bg-stone-100 dark:border-stone-700 dark:hover:bg-stone-900"
												onClick={() => {
													setQuery("");
													onChange(person.id);
												}}
											>
												<UserRound
													size={12}
													aria-hidden="true"
													className="shrink-0 text-ink-muted"
												/>
												{person.name}
											</button>
										</li>
									))}
								</ul>
							)}
						</div>
					)}
				</>
			)}
		</section>
	);
}
