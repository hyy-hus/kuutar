import { useForm } from "@tanstack/react-form";
import { Loader2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { FormActions } from "#/components/FormActions";
import { FormSection } from "#/components/FormSection";
import { Input } from "#/components/Input";
import { LanguageSelect } from "#/components/LanguageSelect";
import { useAuth } from "#/hooks/useAuth";
import { useUpdateMe } from "#/hooks/useUsers";

function FieldError({ errors }: { errors: unknown[] }) {
	if (errors.length === 0) return null;
	return (
		<p className="text-xs text-red-600 dark:text-red-400">
			{errors.join(", ")}
		</p>
	);
}

/** Optional emails the user can turn off, as [key, Finnish] pairs for `t` */
const EMAIL_PREFERENCES = [
	{
		name: "email_reminders",
		label: ["muistutuksetSahkopostiin", "Muistutukset"],
		hint: [
			"muistutuksetSahkopostiinOhje",
			"Varausta edeltävänä päivänä klo 9.",
		],
	},
	{
		name: "email_feedback_requests",
		label: ["palautepyynnotSahkopostiin", "Palautepyynnöt"],
		hint: [
			"palautepyynnotSahkopostiinOhje",
			"Varauksen jälkeen. Palautetta voi antaa myös Kuutarissa.",
		],
	},
	{
		name: "email_contact_copies",
		label: ["kopiotYhteyshenkilona", "Kopiot yhteyshenkilönä"],
		hint: [
			"kopiotYhteyshenkilonaOhje",
			"Kun joku merkitsee sähköpostisi varauksensa yhteyshenkilöksi.",
		],
	},
] as const;

export interface ProfileFormProps {
	/** Label of the submit button */
	submitLabel: string;
	/** Also offer a new password (never while an admin acts as the user) */
	withPassword?: boolean;
	/** Replaces the default "Peruuta" button, which resets the form */
	secondaryAction?: ReactNode;
}

/**
 * The signed-in user's own details: name, email, language, the default contact details for
 * new bookings and which optional emails they get. Saving it also counts as checking the
 * profile (#35).
 */
export function ProfileForm({
	submitLabel,
	withPassword = false,
	secondaryAction,
}: ProfileFormProps) {
	const { t } = useTranslation();
	const { user } = useAuth();
	// An admin acting as this user can't change the login credentials
	const ownAccount = !user?.impersonator;
	const updateMe = useUpdateMe();
	const [saved, setSaved] = useState(false);

	const form = useForm({
		defaultValues: {
			name: user?.name ?? "",
			email: user?.email ?? "",
			password: "",
			language: user?.language ?? "fi",
			default_contact_person: user?.default_contact_person ?? "",
			default_contact_email: user?.default_contact_email ?? "",
			default_contact_phone: user?.default_contact_phone ?? "",
			email_reminders: user?.email_reminders ?? true,
			email_feedback_requests: user?.email_feedback_requests ?? true,
			email_contact_copies: user?.email_contact_copies ?? true,
		},
		onSubmit: async ({ value }) => {
			setSaved(false);
			const { password, ...rest } = value;
			// Empty contact strings clear the saved default on the server
			await updateMe.mutateAsync({
				...rest,
				...(password ? { password } : {}),
			});
			form.setFieldValue("password", "");
			setSaved(true);
		},
	});

	if (!user) return null;

	const labelClass = "text-sm font-medium text-stone-900 dark:text-stone-100";

	return (
		<form
			onSubmit={(e) => {
				e.preventDefault();
				e.stopPropagation();
				form.handleSubmit();
			}}
			className="space-y-6"
		>
			<FormSection title={t("perustiedot", "Perustiedot")}>
				<form.Field
					name="name"
					validators={{
						onChange: ({ value }) =>
							!value.trim()
								? t("nimiOnPakollinen", "Nimi on pakollinen")
								: undefined,
					}}
				>
					{(field) => (
						<div className="space-y-1">
							<label htmlFor={field.name} className={labelClass}>
								{t("nimi", "Nimi")}
							</label>
							<Input
								id={field.name}
								value={field.state.value}
								onChange={(e) => field.handleChange(e.target.value)}
								onBlur={field.handleBlur}
								isError={field.state.meta.errors.length > 0}
							/>
							<FieldError errors={field.state.meta.errors} />
						</div>
					)}
				</form.Field>

				<form.Field
					name="email"
					validators={{
						onChange: ({ value }) =>
							!value
								? t("shkpostiOnPakollinen", "Sähköposti on pakollinen")
								: !/\S+@\S+\.\S+/.test(value)
									? t(
											"annaKelvollinenSahkoposti",
											"Anna kelvollinen sähköpostiosoite",
										)
									: undefined,
					}}
				>
					{(field) => (
						<div className="space-y-1">
							<label htmlFor={field.name} className={labelClass}>
								{t("shkposti", "Sähköposti")}
							</label>
							<Input
								id={field.name}
								type="email"
								disabled={!ownAccount}
								value={field.state.value}
								onChange={(e) => field.handleChange(e.target.value)}
								onBlur={field.handleBlur}
								isError={field.state.meta.errors.length > 0}
							/>
							<FieldError errors={field.state.meta.errors} />
						</div>
					)}
				</form.Field>

				<form.Field name="language">
					{(field) => (
						<div className="space-y-1">
							<label htmlFor={field.name} className={labelClass}>
								{t("kieli", "Kieli")}
							</label>
							<LanguageSelect
								id={field.name}
								value={field.state.value}
								onChange={field.handleChange}
								onBlur={field.handleBlur}
							/>
							<p className="text-xs text-stone-600 dark:text-stone-400">
								{t(
									"kieliKuvausSahkoposti",
									"Käyttäjän sähköpostiviestit lähetetään tällä kielellä.",
								)}
							</p>
						</div>
					)}
				</form.Field>
			</FormSection>

			<FormSection
				title={t("oletusyhteystiedot", "Oletusyhteystiedot")}
				description={t(
					"oletusyhteystiedotKuvaus",
					"Täytetään valmiiksi uusiin varauksiin.",
				)}
			>
				<form.Field name="default_contact_person">
					{(field) => (
						<div className="space-y-1">
							<label htmlFor={field.name} className={labelClass}>
								{t("yhteyshenkilo", "Yhteyshenkilö")}
							</label>
							<Input
								id={field.name}
								value={field.state.value}
								onChange={(e) => field.handleChange(e.target.value)}
								placeholder={t("yhteyshenkilonNimi", "Yhteyshenkilön nimi")}
							/>
						</div>
					)}
				</form.Field>

				<div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
					<form.Field
						name="default_contact_email"
						validators={{
							onChange: ({ value }) =>
								value && !/\S+@\S+\.\S+/.test(value)
									? t(
											"annaKelvollinenSahkoposti",
											"Anna kelvollinen sähköpostiosoite",
										)
									: undefined,
						}}
					>
						{(field) => (
							<div className="space-y-1">
								<label htmlFor={field.name} className={labelClass}>
									{t("yhteysSähköposti", "Sähköposti")}
								</label>
								<Input
									id={field.name}
									type="email"
									value={field.state.value}
									onChange={(e) => field.handleChange(e.target.value)}
									onBlur={field.handleBlur}
									isError={field.state.meta.errors.length > 0}
									placeholder={t("esimYhteysSahkoposti", "yhteys@esimerkki.fi")}
								/>
								<FieldError errors={field.state.meta.errors} />
							</div>
						)}
					</form.Field>

					<form.Field name="default_contact_phone">
						{(field) => (
							<div className="space-y-1">
								<label htmlFor={field.name} className={labelClass}>
									{t("puhelinnumero", "Puhelinnumero")}
								</label>
								<Input
									id={field.name}
									type="tel"
									value={field.state.value}
									onChange={(e) => field.handleChange(e.target.value)}
									placeholder="+358..."
								/>
							</div>
						)}
					</form.Field>
				</div>
			</FormSection>

			<FormSection
				title={t("sahkopostiIlmoitukset", "Sähköposti-ilmoitukset")}
				description={t(
					"sahkopostiIlmoituksetKuvaus",
					"Viestit varauksen vastaanottamisesta, vahvistamisesta ja perumisesta sekä kirjautumiskoodit lähetetään aina.",
				)}
			>
				{EMAIL_PREFERENCES.map(({ name, label, hint }) => (
					<form.Field key={name} name={name}>
						{(field) => (
							<label
								htmlFor={field.name}
								className="flex items-start gap-2 text-sm font-medium"
							>
								<input
									id={field.name}
									type="checkbox"
									checked={field.state.value}
									onChange={(e) => field.handleChange(e.target.checked)}
									className="mt-0.5 h-4 w-4 cursor-pointer accent-purple-600"
								/>
								<span>
									{t(...label)}
									<span className="block text-xs font-normal text-stone-600 dark:text-stone-400">
										{t(...hint)}
									</span>
								</span>
							</label>
						)}
					</form.Field>
				))}
			</FormSection>

			{withPassword && ownAccount && (
				<FormSection title={t("salasana", "Salasana")}>
					<form.Field
						name="password"
						validators={{
							onChange: ({ value }) =>
								value && value.length < 8
									? t(
											"salasananOnOltavaVhintn8Merkki",
											"Salasanan on oltava vähintään 8 merkkiä",
										)
									: undefined,
						}}
					>
						{(field) => (
							<div className="space-y-1">
								<label htmlFor={field.name} className={labelClass}>
									{t(
										"uusiSalasanaJtTyhjksiJosEiMuuteta",
										"Uusi salasana (jätä tyhjäksi jos ei muuteta)",
									)}
								</label>
								<Input
									id={field.name}
									type="password"
									autoComplete="new-password"
									value={field.state.value}
									onChange={(e) => field.handleChange(e.target.value)}
									onBlur={field.handleBlur}
									isError={field.state.meta.errors.length > 0}
									placeholder="••••••••"
								/>
								<FieldError errors={field.state.meta.errors} />
							</div>
						)}
					</form.Field>
				</FormSection>
			)}

			{updateMe.isError && (
				<p className="text-xs text-red-600 dark:text-red-400">
					{updateMe.error.message}
				</p>
			)}
			{saved && !updateMe.isPending && (
				<output className="block text-xs text-emerald-700 dark:text-emerald-400">
					{t("tiedotTallennettu", "Tiedot tallennettu.")}
				</output>
			)}

			<form.Subscribe
				selector={(state) => [state.canSubmit, state.isSubmitting] as const}
			>
				{([canSubmit, submitting]) => (
					<FormActions
						cancel={secondaryAction}
						onCancel={() => {
							form.reset();
							setSaved(false);
						}}
					>
						<Button
							type="submit"
							disabled={!canSubmit || submitting || updateMe.isPending}
							className="gap-2"
						>
							{submitting || updateMe.isPending ? (
								<Loader2 className="animate-spin" size={16} />
							) : null}
							<span>{submitLabel}</span>
						</Button>
					</FormActions>
				)}
			</form.Subscribe>
		</form>
	);
}
