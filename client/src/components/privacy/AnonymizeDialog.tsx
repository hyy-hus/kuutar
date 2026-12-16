import { Dialog } from "radix-ui";
import { type ReactNode, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Input } from "#/components/Input";
import type { AnonymizeResult } from "#/hooks/usePrivacy";

/**
 * Confirmation for anonymizing an account (GDPR erasure). Lists what will happen and asks the
 * admin to type the account's email before the danger button works, since it can't be undone.
 * After success, the dialog shows what was done.
 */
export function AnonymizeDialog({
	email,
	name,
	upcomingCount,
	trigger,
	onConfirm,
	onDone,
}: {
	/** The account's current email, which the admin types to confirm */
	email: string;
	name: string;
	/** Bookings still ahead, which will be cancelled */
	upcomingCount: number;
	trigger: ReactNode;
	onConfirm: (confirmEmail: string) => Promise<AnonymizeResult>;
	/** Called when the dialog closes after a successful anonymization */
	onDone?: () => void;
}) {
	const { t } = useTranslation();
	const inputId = useId();
	const [open, setOpen] = useState(false);
	const [typed, setTyped] = useState("");
	const [pending, setPending] = useState(false);
	const [error, setError] = useState<string | null>(null);
	const [result, setResult] = useState<AnonymizeResult | null>(null);
	const matches = typed.trim().toLowerCase() === email.trim().toLowerCase();

	const handleOpenChange = (next: boolean) => {
		setOpen(next);
		if (!next) {
			if (result) onDone?.();
			setTyped("");
			setError(null);
			setResult(null);
		}
	};

	const handleConfirm = async () => {
		setPending(true);
		setError(null);
		try {
			setResult(await onConfirm(typed));
		} catch (e) {
			setError(e instanceof Error ? e.message : String(e));
		} finally {
			setPending(false);
		}
	};

	return (
		<Dialog.Root open={open} onOpenChange={handleOpenChange}>
			<Dialog.Trigger asChild>{trigger}</Dialog.Trigger>
			<Dialog.Portal>
				<Dialog.Overlay className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs" />
				<Dialog.Content className="fixed top-1/2 left-1/2 z-50 w-[calc(100vw-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 space-y-4 rounded-lg border border-stone-200 bg-stone-50 p-5 shadow-xl focus:outline-none dark:border-stone-800 dark:bg-stone-900">
					<div className="space-y-1">
						<Dialog.Title className="text-base font-semibold text-stone-900 dark:text-stone-100">
							{t("anonymisoiHenkilo", "Anonymisoi henkilö")}
						</Dialog.Title>
						<Dialog.Description className="text-xs text-stone-600 dark:text-stone-400">
							{t(
								"anonymisoiKuvaus",
								"Käyttäjän {{name}} tunnistetiedot poistetaan pysyvästi. Toimintoa ei voi perua.",
								{ name },
							)}
						</Dialog.Description>
					</div>

					{result ? (
						<>
							<output className="block space-y-1 text-sm">
								<p className="font-semibold">
									{t("anonymisoitu", "Henkilö on anonymisoitu.")}
								</p>
								<ul className="list-disc space-y-0.5 pl-5 text-stone-700 dark:text-stone-300">
									<li>
										{t(
											"tulosPerututVaraukset",
											"Perutut tulevat varaukset: {{count}}",
											{
												count: result.cancelled_bookings,
											},
										)}
									</li>
									<li>
										{t(
											"tulosYhteystiedot",
											"Yhteystiedot poistettu {{own}} omasta ja {{other}} muiden varauksesta",
											{
												own: result.own_bookings_cleared,
												other: result.other_bookings_cleared,
											},
										)}
									</li>
									<li>
										{t("tulosIstunnot", "Päätetyt istunnot: {{count}}", {
											count: result.sessions_ended,
										})}
									</li>
								</ul>
								{result.outlook_bookings.length > 0 && (
									<p className="text-stone-700 dark:text-stone-300">
										{t(
											"tulosOutlook",
											"Peru nämä Outlookista tuodut varaukset Outlookissa: {{titles}}",
											{
												titles: result.outlook_bookings
													.map((b) => b.title)
													.join(", "),
											},
										)}
									</p>
								)}
								<p className="text-stone-600 dark:text-stone-400">
									{t(
										"tulosMaininnat",
										"Tarkista vielä maininnat muualla hakusivulta ja tyhjennä ne, jotka koskevat henkilöä.",
									)}
								</p>
							</output>
							<div className="flex justify-end">
								<Dialog.Close asChild>
									<Button size="sm">{t("sulje", "Sulje")}</Button>
								</Dialog.Close>
							</div>
						</>
					) : (
						<>
							<ul className="list-disc space-y-1 pl-5 text-sm text-stone-700 dark:text-stone-300">
								<li>
									{t(
										"anonymisoiNimi",
										"Nimi, sähköposti, salasana ja oletusyhteystiedot korvataan, eikä tilille voi enää kirjautua.",
									)}
								</li>
								<li>
									{t(
										"anonymisoiVaraukset",
										"{{count}} tulevaa varausta perutaan ilman sähköposti-ilmoitusta. Menneet varaukset ja palautteet jäävät tilastoihin nimellä ”Poistettu käyttäjä”.",
										{ count: upcomingCount },
									)}
								</li>
								<li>
									{t(
										"anonymisoiYhteystiedot",
										"Yhteystiedot poistetaan hänen varauksistaan ja muiden varauksista, joissa on hänen sähköpostinsa. Istunnot, kalenterilinkki ja kirjautumistiedot poistetaan.",
									)}
								</li>
								<li>
									{t(
										"anonymisoiLoki",
										"Tapahtumaloki säilyy vuoden ajan, kuten muillakin.",
									)}
								</li>
							</ul>
							<div className="space-y-1">
								<label htmlFor={inputId} className="text-xs font-medium">
									{t(
										"kirjoitaSahkopostiVahvistukseksi",
										"Kirjoita vahvistukseksi sähköposti {{email}}",
										{ email },
									)}
								</label>
								<Input
									id={inputId}
									size="sm"
									autoComplete="off"
									value={typed}
									onChange={(e) => setTyped(e.target.value)}
								/>
							</div>
							{error && (
								<p role="alert" className="text-xs text-rose-600">
									{error}
								</p>
							)}
							<div className="flex justify-end gap-2">
								<Dialog.Close asChild>
									<Button variant="ghost" size="sm">
										{t("cancel", "Peruuta")}
									</Button>
								</Dialog.Close>
								<Button
									variant="danger"
									size="sm"
									onClick={handleConfirm}
									disabled={!matches || pending}
								>
									{t("anonymisoiPysyvasti", "Anonymisoi pysyvästi")}
								</Button>
							</div>
						</>
					)}
				</Dialog.Content>
			</Dialog.Portal>
		</Dialog.Root>
	);
}
