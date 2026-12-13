import { useRouterState } from "@tanstack/react-router";
import { CheckCircle2, Loader2 } from "lucide-react";
import { Dialog } from "radix-ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAuth } from "#/hooks/useAuth";
import { useSubmitBugReport } from "#/hooks/useFeedback";
import { useHealth } from "#/hooks/useHealth";
import {
	type BugReportContext,
	buildBugReportContext,
	onOpenBugReportDialog,
} from "#/utils/bugReport";
import { describeUserAgent } from "#/utils/userAgent";
import { Button } from "./Button";
import { Input } from "./Input";
import { Textarea } from "./Textarea";

const MAX_MESSAGE_LENGTH = 5000;

export interface BugReportSubmission {
	message: string;
	wants_reply: boolean;
	reply_email: string | null;
}

export interface BugReportDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	/** The signed-in user's email, pre-filled as the reply address; null for guests */
	email: string | null;
	/** What will be sent along, shown so the reporter knows */
	context: BugReportContext;
	/** Rejects with an Error whose message is shown */
	onSubmit: (report: BugReportSubmission) => Promise<void>;
}

/** "Report a problem": what happened, and where to reply if the reporter wants an answer */
export function BugReportDialog({
	open,
	onOpenChange,
	email,
	context,
	onSubmit,
}: BugReportDialogProps) {
	const { t } = useTranslation();
	const [message, setMessage] = useState("");
	const [wantsReply, setWantsReply] = useState(false);
	const [replyEmail, setReplyEmail] = useState(email ?? "");
	const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
	const [error, setError] = useState<string | null>(null);
	const [showErrors, setShowErrors] = useState(false);
	const ids = { message: useId(), email: useId(), reply: useId() };

	const reset = () => {
		setMessage("");
		setWantsReply(false);
		setReplyEmail(email ?? "");
		setState("idle");
		setError(null);
		setShowErrors(false);
	};

	const handleOpenChange = (next: boolean) => {
		// Keep a draft when closed by accident; start over after a sent report
		if (!next && state === "sent") reset();
		onOpenChange(next);
	};

	const messageMissing = message.trim() === "";
	const emailInvalid =
		wantsReply && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(replyEmail.trim());

	const handleSubmit = async (e: React.FormEvent) => {
		e.preventDefault();
		setShowErrors(true);
		if (messageMissing || emailInvalid) return;
		setState("sending");
		setError(null);
		try {
			await onSubmit({
				message: message.trim(),
				wants_reply: wantsReply,
				reply_email: wantsReply ? replyEmail.trim() : null,
			});
			setState("sent");
		} catch (err) {
			setState("idle");
			setError((err as Error).message);
		}
	};

	const browser = describeUserAgent(navigator.userAgent);
	const contextRows: [string, string][] = [
		[t("sivu", "Sivu"), context.href],
		...(context.previousHref
			? [
					[t("edellinenSivu", "Edellinen sivu"), context.previousHref] as [
						string,
						string,
					],
				]
			: []),
		...(browser ? [[t("selain", "Selain"), browser] as [string, string]] : []),
		[
			t("kieliJaTeema", "Kieli ja teema"),
			`${context.locale}, ${context.theme}`,
		],
		[t("naytonKoko", "Näytön koko"), context.viewport],
		[
			t("versio", "Versio"),
			[context.clientVersion, context.clientCommit, context.serverVersion]
				.filter(Boolean)
				.join(" / "),
		],
		[
			t("viimeaikaisetVirheet", "Viimeaikaiset virheet"),
			String(context.recentErrors.length),
		],
	];

	return (
		<Dialog.Root open={open} onOpenChange={handleOpenChange}>
			<Dialog.Portal>
				<Dialog.Overlay className="fixed inset-0 bg-black/60 backdrop-blur-xs z-50" />
				<Dialog.Content className="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 w-[calc(100vw-2rem)] max-w-lg max-h-[calc(100vh-2rem)] overflow-y-auto p-5 bg-stone-50 dark:bg-stone-900 border border-stone-200 dark:border-stone-800 rounded-lg shadow-xl z-50 focus:outline-none space-y-4">
					<div className="space-y-1">
						<Dialog.Title className="text-base font-semibold text-stone-900 dark:text-stone-100">
							{t("ilmoitaOngelmasta", "Ilmoita ongelmasta")}
						</Dialog.Title>
						<Dialog.Description className="text-xs text-stone-600 dark:text-stone-400">
							{t(
								"ilmoitaOngelmastaKuvaus",
								"Kerro, mikä meni pieleen. Ilmoitus menee ylläpidolle, ja sen mukana lähtee tieto sivusta, jolla olit.",
							)}
						</Dialog.Description>
					</div>

					{state === "sent" ? (
						<div className="space-y-4">
							<output className="flex items-start gap-2 text-sm text-stone-800 dark:text-stone-200">
								<CheckCircle2
									size={18}
									className="mt-0.5 shrink-0 text-status-success-ink"
									aria-hidden="true"
								/>
								<span>
									{wantsReply
										? t(
												"kiitosIlmoituksestaVastaus",
												"Kiitos ilmoituksesta! Vastaamme osoitteeseen {{email}}.",
												{ email: replyEmail.trim() },
											)
										: t("kiitosIlmoituksesta", "Kiitos ilmoituksesta!")}
								</span>
							</output>
							<div className="flex justify-end">
								<Dialog.Close asChild>
									<Button size="sm">{t("sulje", "Sulje")}</Button>
								</Dialog.Close>
							</div>
						</div>
					) : (
						<form onSubmit={handleSubmit} noValidate className="space-y-4">
							<div className="space-y-1">
								<label
									htmlFor={ids.message}
									className="text-sm font-medium text-stone-800 dark:text-stone-200"
								>
									{t("mitaTapahtui", "Mitä tapahtui?")}{" "}
									<span aria-hidden="true">*</span>
								</label>
								<Textarea
									id={ids.message}
									value={message}
									onChange={(e) => setMessage(e.target.value)}
									maxLength={MAX_MESSAGE_LENGTH}
									rows={5}
									aria-required="true"
									aria-invalid={showErrors && messageMissing}
									isError={showErrors && messageMissing}
									placeholder={t(
										"mitaTapahtuiPlaceholder",
										"Mitä yritit tehdä, ja mitä tapahtui sen sijaan?",
									)}
								/>
								{showErrors && messageMissing && (
									<p className="text-xs text-red-600 dark:text-red-400">
										{t("kerroMitaTapahtui", "Kerro lyhyesti, mitä tapahtui.")}
									</p>
								)}
							</div>

							<div className="space-y-2">
								<label
									htmlFor={ids.reply}
									className="flex items-center gap-2 text-sm text-stone-800 dark:text-stone-200"
								>
									<input
										id={ids.reply}
										type="checkbox"
										checked={wantsReply}
										onChange={(e) => setWantsReply(e.target.checked)}
										className="h-4 w-4 cursor-pointer accent-purple-600"
									/>
									{t("haluanVastauksen", "Haluan vastauksen")}
								</label>
								{wantsReply && (
									<div className="space-y-1 pl-6">
										<label
											htmlFor={ids.email}
											className="text-sm font-medium text-stone-800 dark:text-stone-200"
										>
											{t("vastausosoite", "Sähköposti vastausta varten")}{" "}
											<span aria-hidden="true">*</span>
										</label>
										<Input
											id={ids.email}
											type="email"
											autoComplete="email"
											value={replyEmail}
											onChange={(e) => setReplyEmail(e.target.value)}
											aria-required="true"
											aria-invalid={showErrors && emailInvalid}
											isError={showErrors && emailInvalid}
										/>
										{showErrors && emailInvalid && (
											<p className="text-xs text-red-600 dark:text-red-400">
												{t(
													"annaToimivaSahkoposti",
													"Anna toimiva sähköpostiosoite.",
												)}
											</p>
										)}
									</div>
								)}
							</div>

							<details className="text-xs text-stone-600 dark:text-stone-400">
								<summary className="focus-ring w-fit cursor-pointer select-none hover:underline">
									{t("mitaLahetetaan", "Mitä ilmoituksen mukana lähetetään?")}
								</summary>
								<dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
									{contextRows.map(([label, value]) => (
										<div key={label} className="contents">
											<dt>{label}</dt>
											<dd className="break-all font-mono text-stone-800 dark:text-stone-200">
												{value}
											</dd>
										</div>
									))}
								</dl>
							</details>

							{error && (
								<p
									role="alert"
									className="text-xs text-red-600 dark:text-red-400"
								>
									{error}
								</p>
							)}

							<div className="flex justify-end gap-2">
								<Dialog.Close asChild>
									<Button type="button" variant="ghost" size="sm">
										{t("cancel", "Peruuta")}
									</Button>
								</Dialog.Close>
								<Button type="submit" size="sm" disabled={state === "sending"}>
									{state === "sending" && (
										<Loader2 className="animate-spin" size={14} />
									)}
									{t("lahetaIlmoitus", "Lähetä ilmoitus")}
								</Button>
							</div>
						</form>
					)}
				</Dialog.Content>
			</Dialog.Portal>
		</Dialog.Root>
	);
}

/**
 * `BugReportDialog` wired to the app: mounted once in the layout and opened from anywhere
 * with `openBugReportDialog()`. Remembers the previous page so the report can tell where the
 * reporter came from.
 */
export function BugReportDialogHost() {
	const { i18n } = useTranslation();
	const { user, isAuthenticated } = useAuth();
	const { data: health } = useHealth();
	const submit = useSubmitBugReport();
	const href = useRouterState({ select: (s) => s.location.href });
	const [open, setOpen] = useState(false);
	const [context, setContext] = useState<BugReportContext | null>(null);
	const current = useRef(href);
	const previous = useRef<string | null>(null);

	useEffect(() => {
		if (href !== current.current) {
			previous.current = current.current;
			current.current = href;
		}
	}, [href]);

	useEffect(
		() =>
			onOpenBugReportDialog(() => {
				// Taken when the dialog opens, so it describes the page the problem was on
				setContext(
					buildBugReportContext({
						href: current.current,
						previousHref: previous.current,
						locale: i18n.language,
						serverVersion: health?.version ?? null,
					}),
				);
				setOpen(true);
			}),
		[i18n.language, health?.version],
	);

	if (!context) return null;
	return (
		<BugReportDialog
			open={open}
			onOpenChange={setOpen}
			email={isAuthenticated ? (user?.email ?? null) : null}
			context={context}
			onSubmit={async (report) => {
				await submit.mutateAsync({ ...report, context: { ...context } });
			}}
		/>
	);
}
