// src/components/SearchBar.tsx

import { useNavigate } from "@tanstack/react-router";
import { Box, Calendar, Loader2, Search, UserRound, X } from "lucide-react";
import { Popover } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Input } from "#/components/Input";
import { useMe } from "#/hooks/useAuth";
import { usePeopleSearch } from "#/hooks/usePeople";
import { useSearch } from "#/hooks/useSearch";
import { cn } from "#/utils/cn";
import { getLocalizedPlainText } from "#/utils/richText";

export interface SearchBarProps {
	onSearch?: (query: string) => void;
}

export function SearchBar({ onSearch }: SearchBarProps) {
	const { t, i18n } = useTranslation();
	const [query, setQuery] = useState("");
	const [isOpen, setIsOpen] = useState(false);
	const inputRef = useRef<HTMLInputElement>(null);
	const previousElementRef = useRef<HTMLElement | null>(null);
	const navigate = useNavigate();

	const {
		resources,
		reservations,
		isLoading: loadingReservations,
	} = useSearch(query);
	// Finding people is for signed-in users only
	const { data: me } = useMe();
	const signedIn = Boolean(me);
	const { people, isLoading: loadingPeople } = usePeopleSearch(
		query,
		signedIn && isOpen,
	);

	const handleEscape = () => {
		setQuery("");
		onSearch?.("");
		setIsOpen(false);
		if (previousElementRef.current) {
			previousElementRef.current.focus();
			previousElementRef.current = null;
		} else {
			inputRef.current?.blur();
		}
	};

	// Global Ctrl+K / Cmd+K listener
	useEffect(() => {
		const handleKeyDown = (e: KeyboardEvent) => {
			if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
				e.preventDefault();

				if (
					document.activeElement instanceof HTMLElement &&
					document.activeElement !== inputRef.current
				) {
					previousElementRef.current = document.activeElement;
				}

				inputRef.current?.focus();
				setIsOpen(true);
			}
		};

		window.addEventListener("keydown", handleKeyDown);
		return () => window.removeEventListener("keydown", handleKeyDown);
	}, []);

	const handleClear = () => {
		setQuery("");
		onSearch?.("");
		inputRef.current?.focus();
	};

	const handleSelectResource = (resourceId: string) => {
		setIsOpen(false);
		setQuery("");
		navigate({
			to: "/calendar",
			search: { resources: [resourceId] },
		});
	};

	const handleSelectReservation = (reservationId: string) => {
		setIsOpen(false);
		setQuery("");
		navigate({
			to: "/reservations/$id",
			params: { id: reservationId },
		});
	};

	const handleSelectPerson = (personId: string) => {
		setIsOpen(false);
		setQuery("");
		navigate({ to: "/people/$id", params: { id: personId } });
	};

	const hasResults =
		people.length > 0 || resources.length > 0 || reservations.length > 0;
	const isLoading = loadingReservations || (!hasResults && loadingPeople);

	return (
		<div className="inline-block w-72">
			<Popover.Root open={isOpen} onOpenChange={setIsOpen}>
				<Popover.Anchor asChild>
					<div className="relative flex items-center w-full">
						<Input
							ref={inputRef}
							type="text"
							value={query}
							onChange={(e) => {
								setQuery(e.target.value);
								onSearch?.(e.target.value);
								if (!isOpen) setIsOpen(true);
							}}
							onFocus={(e) => {
								setIsOpen(true);
								if (
									e.relatedTarget instanceof HTMLElement &&
									e.relatedTarget !== inputRef.current
								) {
									previousElementRef.current = e.relatedTarget;
								}
							}}
							onKeyDown={(e) => {
								if (e.key === "Escape") {
									e.preventDefault();
									handleEscape();
								}
							}}
							placeholder={
								signedIn
									? t(
											"etsiVarauksiaTilojaJaHenkiloita",
											"Etsi varauksia, tiloja ja henkilöitä",
										)
									: t("etsiVarauksiaJaTiloja", "Etsi varauksia ja tiloja")
							}
							aria-keyshortcuts="Control+K Meta+K"
							className={cn(
								"w-full transition-all duration-150 text-sm",
								query ? "pr-16" : "pr-20",
								isOpen &&
									"rounded-b-none border-stone-400 dark:border-stone-400 border-b-transparent focus-visible:outline-none",
							)}
						/>
						<div className="absolute right-1 flex items-center gap-0.5">
							{query && (
								<Button
									type="button"
									variant="ghost"
									size="icon"
									onClick={handleClear}
									className="text-stone-400 hover:text-stone-700 dark:text-stone-500 dark:hover:text-stone-200 h-7 w-7"
									aria-label={t("clearInput", "Clear input")}
								>
									<X size={14} />
								</Button>
							)}
							{!query && (
								<kbd className="hidden md:inline-flex items-center h-5 px-1.5 rounded-sm border border-stone-300 dark:border-stone-700 bg-stone-100 dark:bg-stone-800 text-xs font-mono text-stone-600 dark:text-stone-400 pointer-events-none">
									{"Ctrl K"}
								</kbd>
							)}
							<span
								className="inline-flex h-7 w-7 items-center justify-center text-stone-500 dark:text-stone-400 pointer-events-none"
								aria-hidden="true"
							>
								<Search size={15} />
							</span>
						</div>
					</div>
				</Popover.Anchor>

				<Popover.Portal>
					<Popover.Content
						onOpenAutoFocus={(e) => e.preventDefault()}
						onEscapeKeyDown={(e) => {
							e.preventDefault();
							handleEscape();
						}}
						sideOffset={-1}
						align="start"
						style={{ width: "var(--radix-popper-anchor-width)" }}
						className={cn(
							"p-2 bg-stone-50 dark:bg-stone-900 z-50 focus:outline-none max-w-none box-border max-h-80 overflow-y-auto",
							"border border-t-0 border-stone-400 dark:border-stone-400 rounded-b-md shadow-lg",
							"origin-top data-[state=open]:animate-in data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=open]:fade-in-0 data-[state=closed]:zoom-out-95 data-[state=open]:zoom-in-95",
						)}
					>
						{!query.trim() ? (
							<div className="p-2 text-xs text-stone-400 dark:text-stone-500 font-mono">
								{t(
									"kirjoitaHakeaksesiVarauksiaTaiResursseja",
									"Kirjoita hakeaksesi varauksia tai resursseja...",
								)}
							</div>
						) : isLoading ? (
							<div className="p-3 flex items-center gap-2 text-xs font-mono text-stone-500">
								<Loader2 size={14} className="animate-spin" />
								<span>{t("haetaanTuloksia", "Haetaan tuloksia...")}</span>
							</div>
						) : !hasResults ? (
							<div className="p-2 text-xs text-stone-500 font-mono">
								{t(
									"eiTuloksiaHakusanallaQuotqueryquot",
									"Ei tuloksia hakusanalla &quot;{{query}}&quot;",
									{ query },
								)}
							</div>
						) : (
							<div className="space-y-3">
								{/* Matched people */}
								{people.length > 0 && (
									<div className="space-y-1">
										<div className="text-xs font-mono font-bold tracking-wider text-stone-400 dark:text-stone-500 uppercase px-1">
											{t("henkilotLength", "Henkilöt ({{length}})", {
												length: people.length,
											})}
										</div>
										{people.slice(0, 5).map((person) => (
											<button
												key={person.id}
												type="button"
												onClick={() => handleSelectPerson(person.id)}
												className="w-full text-left p-2 rounded hover:bg-stone-200 dark:hover:bg-stone-800 transition-colors flex items-center gap-2.5"
											>
												<UserRound
													size={14}
													className="text-sky-600 dark:text-sky-400 shrink-0"
												/>
												<span className="text-xs font-bold text-stone-900 dark:text-stone-100 truncate">
													{person.name}
												</span>
											</button>
										))}
									</div>
								)}

								{/* Matched Reservations */}
								{reservations.length > 0 && (
									<div className="space-y-1">
										<div className="text-xs font-mono font-bold tracking-wider text-stone-400 dark:text-stone-500 uppercase px-1">
											{t("varauksetLength", "Varaukset ({{length}})", {
												length: reservations.length,
											})}
										</div>
										{reservations.slice(0, 5).map((res) => (
											<button
												key={res.id}
												type="button"
												onClick={() => handleSelectReservation(res.id)}
												className="w-full text-left p-2 rounded hover:bg-stone-200 dark:hover:bg-stone-800 transition-colors flex items-start gap-2.5 group"
											>
												<Calendar
													size={14}
													className="mt-0.5 text-purple-600 dark:text-purple-400 shrink-0"
												/>
												<div className="min-w-0 flex-1">
													<div className="text-xs font-bold text-stone-900 dark:text-stone-100 truncate">
														{res.title}
													</div>
													{res.description && (
														<div className="text-xs text-stone-500 dark:text-stone-400 truncate font-mono">
															{getLocalizedPlainText(
																res.description,
																i18n.language,
															)}
														</div>
													)}
												</div>
											</button>
										))}
									</div>
								)}

								{/* Matched Resources */}
								{resources.length > 0 && (
									<div className="space-y-1">
										<div className="text-xs font-mono font-bold tracking-wider text-stone-400 dark:text-stone-500 uppercase px-1">
											{t("resurssitLength", "Resurssit ({{length}})", {
												length: resources.length,
											})}
										</div>
										{resources.slice(0, 5).map((res) => (
											<button
												key={res.id}
												type="button"
												onClick={() => handleSelectResource(res.id)}
												className="w-full text-left p-2 rounded hover:bg-stone-200 dark:hover:bg-stone-800 transition-colors flex items-center gap-2.5"
											>
												<Box
													size={14}
													className="text-emerald-600 dark:text-emerald-400 shrink-0"
												/>
												<span className="text-xs font-bold text-stone-900 dark:text-stone-100 truncate">
													{res.name}
												</span>
											</button>
										))}
									</div>
								)}
							</div>
						)}
					</Popover.Content>
				</Popover.Portal>
			</Popover.Root>
		</div>
	);
}
