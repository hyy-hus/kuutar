import { Loader2, UserRound, X } from "lucide-react";
import { Popover } from "radix-ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { MIN_PERSON_QUERY, usePeopleSearch } from "#/hooks/usePeople";
import { cn } from "#/utils/cn";
import { Button } from "./Button";
import { Input } from "./Input";

export interface PersonFilterProps {
	/** The chosen person's id; none shows everyone's bookings */
	personId?: string;
	/** Their name, once known (shown on the chip) */
	personName?: string;
	onChange: (personId: string | undefined) => void;
	className?: string;
}

/**
 * Toolbar filter for one booker: a "Varaaja" button that opens a name search, or, once a
 * person is chosen, a removable "Varaaja: Name" chip. For signed-in users only (the search
 * needs it).
 */
export function PersonFilter({
	personId,
	personName,
	onChange,
	className,
}: PersonFilterProps) {
	const { t } = useTranslation();
	const [open, setOpen] = useState(false);
	const [query, setQuery] = useState("");
	const { people, isLoading } = usePeopleSearch(query, open);
	const inputId = useId();
	const short = query.trim().length < MIN_PERSON_QUERY;

	if (personId) {
		return (
			<span
				className={cn(
					"inline-flex h-8 max-w-full min-w-0 items-center gap-1 rounded-md border border-stone-400 bg-stone-200 pl-3 text-xs dark:border-stone-600 dark:bg-stone-800",
					className,
				)}
			>
				<UserRound size={14} aria-hidden="true" className="shrink-0" />
				<span className="min-w-0 truncate">
					<span className="font-medium">{t("varaaja", "Varaaja")}:</span>{" "}
					{personName ?? "…"}
				</span>
				<button
					type="button"
					onClick={() => onChange(undefined)}
					aria-label={t("naytaKaikkienVaraukset", "Näytä kaikkien varaukset")}
					title={t("naytaKaikkienVaraukset", "Näytä kaikkien varaukset")}
					className="focus-ring inline-flex h-full w-7 shrink-0 items-center justify-center rounded-r-md hover:bg-stone-300 dark:hover:bg-stone-700"
				>
					<X size={14} aria-hidden="true" />
				</button>
			</span>
		);
	}

	return (
		<Popover.Root
			open={open}
			onOpenChange={(next) => {
				setOpen(next);
				if (!next) setQuery("");
			}}
		>
			<Popover.Trigger asChild>
				<Button
					variant="outline"
					size="sm"
					className={cn("gap-1.5", className)}
				>
					<UserRound size={16} aria-hidden="true" />
					{t("varaaja", "Varaaja")}
				</Button>
			</Popover.Trigger>
			<Popover.Portal>
				<Popover.Content
					align="end"
					sideOffset={6}
					collisionPadding={16}
					className="z-50 w-72 max-w-[calc(100vw-2rem)] space-y-2 rounded-md border border-line-strong bg-surface-raised p-3 text-ink focus:outline-none"
				>
					<label htmlFor={inputId} className="text-xs font-medium">
						{t("naytaHenkilonVaraukset", "Näytä yhden henkilön varaukset")}
					</label>
					<Input
						id={inputId}
						size="sm"
						autoFocus
						autoComplete="off"
						placeholder={t("haeNimella", "Hae nimellä")}
						value={query}
						onChange={(e) => setQuery(e.target.value)}
					/>
					<div aria-live="polite" className="text-xs text-ink-muted">
						{short ? (
							t(
								"kirjoitaVahintaanMerkkia",
								"Kirjoita vähintään {{count}} merkkiä.",
								{
									count: MIN_PERSON_QUERY,
								},
							)
						) : isLoading && people.length === 0 ? (
							<Loader2 size={14} className="animate-spin" aria-hidden="true" />
						) : people.length === 0 ? (
							t(
								"eiHenkiloita",
								"Ei henkilöitä, joilla olisi näkyviä varauksia.",
							)
						) : null}
					</div>
					{!short && people.length > 0 && (
						<ul className="space-y-0.5">
							{people.map((person) => (
								<li key={person.id}>
									<button
										type="button"
										className="focus-ring flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-sm hover:bg-stone-200 dark:hover:bg-stone-800"
										onClick={() => {
											setOpen(false);
											setQuery("");
											onChange(person.id);
										}}
									>
										<UserRound
											size={14}
											aria-hidden="true"
											className="shrink-0 text-ink-muted"
										/>
										<span className="truncate">{person.name}</span>
									</button>
								</li>
							))}
						</ul>
					)}
				</Popover.Content>
			</Popover.Portal>
		</Popover.Root>
	);
}
