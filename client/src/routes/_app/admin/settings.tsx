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
import { PageHeader } from "#/components/PageHeader";
import {
	useBookingSettings,
	useUpdateBookingSettings,
} from "#/hooks/useSettings";
import { requireAdminGuard } from "#/utils/authGuard";
import type { WindowRule } from "#/utils/bookingWindow";

export const Route = createFileRoute("/_app/admin/settings")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: BookingSettingsPage,
});

/** System-wide booking settings: the default booking window of every resource and whether
 * reminder emails are on */
function BookingSettingsPage() {
	const { t } = useTranslation();
	const { data: settings, isLoading, isError } = useBookingSettings();
	const save = useUpdateBookingSettings();
	const [rule, setRule] = useState<WindowRule | null>(null);
	const [reminders, setReminders] = useState(false);
	const [saved, setSaved] = useState(false);
	const remindersId = useId();

	// Start from the saved settings once they have loaded
	useEffect(() => {
		if (settings && rule === null) {
			setRule(settings.booking_window);
			setReminders(settings.reminders_enabled ?? false);
		}
	}, [settings, rule]);

	const windowChanged =
		rule !== null &&
		settings !== undefined &&
		JSON.stringify(rule) !== JSON.stringify(settings.booking_window);
	const remindersChanged =
		settings !== undefined &&
		reminders !== (settings.reminders_enabled ?? false);
	const changed = windowChanged || remindersChanged;

	const handleSave = async () => {
		if (!rule) return;
		setSaved(false);
		await save.mutateAsync({
			booking_window: rule,
			reminders_enabled: reminders,
		});
		setSaved(true);
	};

	return (
		<FormLayout>
			<PageHeader
				title={t("varausasetukset", "Varausasetukset")}
				subtitle={t(
					"varausasetuksetKuvaus",
					"Koskevat kaikkia resursseja, joille ei ole asetettu omaa arvoa.",
				)}
			/>

			{isLoading || rule === null ? (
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

					{save.error && (
						<Callout variant="danger">{save.error.message}</Callout>
					)}
					{saved && !changed && (
						<Callout variant="success">
							{t("asetuksetTallennettu", "Asetukset tallennettu.")}
						</Callout>
					)}

					<FormActions>
						<Button type="submit" disabled={!changed || save.isPending}>
							{save.isPending ? (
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
