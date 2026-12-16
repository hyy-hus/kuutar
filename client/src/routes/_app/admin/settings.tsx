import { createFileRoute } from "@tanstack/react-router";
import { Loader2, Save } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import {
	BookingWindowFields,
	WindowSummary,
} from "#/components/BookingWindowFields";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { FormActions } from "#/components/FormActions";
import { FormLayout } from "#/components/FormLayout";
import { FormSection } from "#/components/FormSection";
import { Input } from "#/components/Input";
import { PageHeader } from "#/components/PageHeader";
import {
	useBookingSettings,
	useProfileSettings,
	useUpdateBookingSettings,
	useUpdateProfileSettings,
} from "#/hooks/useSettings";
import { requireAdminGuard } from "#/utils/authGuard";
import type { WindowRule } from "#/utils/bookingWindow";

export const Route = createFileRoute("/_app/admin/settings")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: SettingsPage,
});

const DEFAULT_REVIEW_DAYS = 365;

/** System-wide settings: the default booking window of every resource, whether reminder
 * emails are on and how often users check their profile */
function SettingsPage() {
	const { t } = useTranslation();
	const booking = useBookingSettings();
	const profile = useProfileSettings();
	const settings = booking.data;
	const isLoading = booking.isLoading || profile.isLoading;
	const isError = booking.isError || profile.isError;
	const save = useUpdateBookingSettings();
	const saveProfile = useUpdateProfileSettings();
	const [rule, setRule] = useState<WindowRule | null>(null);
	const [reminders, setReminders] = useState(false);
	const [reviewOn, setReviewOn] = useState(true);
	const [reviewDays, setReviewDays] = useState(String(DEFAULT_REVIEW_DAYS));
	const [profileLoaded, setProfileLoaded] = useState(false);
	const [saved, setSaved] = useState(false);
	const remindersId = useId();
	const reviewOnId = useId();
	const reviewDaysId = useId();

	// Start from the saved settings once they have loaded
	useEffect(() => {
		if (settings && rule === null) {
			setRule(settings.booking_window);
			setReminders(settings.reminders_enabled ?? false);
		}
	}, [settings, rule]);
	useEffect(() => {
		if (profile.data && !profileLoaded) {
			const days = profile.data.review_interval_days;
			setReviewOn(days != null);
			setReviewDays(String(days ?? DEFAULT_REVIEW_DAYS));
			setProfileLoaded(true);
		}
	}, [profile.data, profileLoaded]);

	const windowChanged =
		rule !== null &&
		settings !== undefined &&
		JSON.stringify(rule) !== JSON.stringify(settings.booking_window);
	const remindersChanged =
		settings !== undefined &&
		reminders !== (settings.reminders_enabled ?? false);
	const parsedDays = Number(reviewDays);
	const daysValid =
		!reviewOn ||
		(Number.isInteger(parsedDays) && parsedDays >= 1 && parsedDays <= 3650);
	const reviewInterval = reviewOn ? parsedDays : null;
	const profileChanged =
		profile.data !== undefined &&
		reviewInterval !== (profile.data.review_interval_days ?? null);
	const changed = windowChanged || remindersChanged || profileChanged;

	const handleSave = async () => {
		if (!rule || !daysValid) return;
		setSaved(false);
		if (windowChanged || remindersChanged) {
			await save.mutateAsync({
				booking_window: rule,
				reminders_enabled: reminders,
			});
		}
		if (profileChanged) {
			await saveProfile.mutateAsync({ review_interval_days: reviewInterval });
		}
		setSaved(true);
	};
	const saveError = save.error ?? saveProfile.error;
	const saving = save.isPending || saveProfile.isPending;

	return (
		<FormLayout>
			<PageHeader title={t("yleisetAsetukset", "Yleiset asetukset")} />

			{isLoading || rule === null || !profileLoaded ? (
				isError ? (
					<Callout variant="danger">
						{t("asetustenHakuEpaonnistui", "Asetusten hakeminen epäonnistui.")}
					</Callout>
				) : (
					<div className="flex items-center gap-2 text-stone-600 dark:text-stone-400">
						<Loader2 size={18} className="animate-spin" />
						<span>{t("ladataan", "Ladataan...")}</span>
					</div>
				)
			) : (
				<form
					className="space-y-6"
					onSubmit={(e) => {
						e.preventDefault();
						handleSave();
					}}
				>
					<FormSection
						title={t("varausikkuna", "Varausikkuna")}
						description={t(
							"varausikkunaKuvaus",
							"Kuinka pitkälle eteenpäin käyttäjät voivat varata. Resurssi voi käyttää omaa varausikkunaansa.",
						)}
					>
						<BookingWindowFields
							value={rule}
							onChange={(next) => {
								setRule(next);
								setSaved(false);
							}}
						/>
						{!windowChanged && settings?.booking_window_state && (
							<p className="text-sm font-medium text-stone-800 dark:text-stone-200">
								<WindowSummary state={settings.booking_window_state} />
							</p>
						)}
					</FormSection>

					<FormSection
						title={t("muistutusviestit", "Muistutusviestit")}
						description={t(
							"muistutusviestitKuvaus",
							"Varaaja saa sähköpostimuistutuksen jokaista vahvistettua varausta edeltävänä päivänä klo 9. Resurssi voi poiketa tästä.",
						)}
					>
						<label
							htmlFor={remindersId}
							className="flex items-start gap-2 text-sm font-medium"
						>
							<input
								id={remindersId}
								type="checkbox"
								checked={reminders}
								onChange={(e) => {
									setReminders(e.target.checked);
									setSaved(false);
								}}
								className="mt-0.5 h-4 w-4 cursor-pointer accent-purple-600"
							/>
							<span>
								{t("lahetaMuistutukset", "Lähetä muistutukset")}
								<span className="block text-xs font-normal text-stone-600 dark:text-stone-400">
									{t(
										"lahetaMuistutuksetOhje",
										"Muistutus lähtee vain varaajalle, ja siinä on linkki varaukseen. Muistutusta ei lähetetä varauksista, jotka on tehty vasta muistutusten lähdettyä. Viestin sisältöä voi muokata sähköpostipohjissa.",
									)}
								</span>
							</span>
						</label>
					</FormSection>

					<FormSection
						title={t("profiilinTarkistus", "Tietojen tarkistus")}
						description={t(
							"profiilinTarkistusKuvaus",
							"Käyttäjät tarkistavat ja vahvistavat omat tietonsa ennen kuin pääsevät jatkamaan, kun edellisestä tarkistuksesta on kulunut tämän verran aikaa.",
						)}
					>
						<label
							htmlFor={reviewOnId}
							className="flex items-start gap-2 text-sm font-medium"
						>
							<input
								id={reviewOnId}
								type="checkbox"
								checked={reviewOn}
								onChange={(e) => {
									setReviewOn(e.target.checked);
									setSaved(false);
								}}
								className="mt-0.5 h-4 w-4 cursor-pointer accent-purple-600"
							/>
							<span>
								{t(
									"pyydaTarkistamaanTiedot",
									"Pyydä käyttäjiä tarkistamaan tietonsa",
								)}
							</span>
						</label>
						{reviewOn && (
							<div className="space-y-1">
								<label
									htmlFor={reviewDaysId}
									className="text-sm font-medium text-stone-900 dark:text-stone-100"
								>
									{t("tarkistusvaliPaivina", "Tarkistusväli (päivää)")}
								</label>
								<Input
									id={reviewDaysId}
									type="number"
									inputMode="numeric"
									min={1}
									max={3650}
									className="w-32"
									value={reviewDays}
									isError={!daysValid}
									onChange={(e) => {
										setReviewDays(e.target.value);
										setSaved(false);
									}}
								/>
								{!daysValid && (
									<p className="text-xs text-red-600 dark:text-red-400">
										{t("tarkistusvaliVirhe", "Anna 1–3650 päivää.")}
									</p>
								)}
							</div>
						)}
					</FormSection>

					{saveError && <Callout variant="danger">{saveError.message}</Callout>}
					{saved && !changed && (
						<Callout variant="success">
							{t("asetuksetTallennettu", "Asetukset tallennettu.")}
						</Callout>
					)}

					<FormActions>
						<Button type="submit" disabled={!changed || !daysValid || saving}>
							{saving ? (
								<Loader2 size={16} className="animate-spin" />
							) : (
								<Save size={16} aria-hidden="true" />
							)}
							{t("tallennaMuutokset", "Tallenna muutokset")}
						</Button>
					</FormActions>
				</form>
			)}
		</FormLayout>
	);
}
