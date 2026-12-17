import { LogOut } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { Chip } from "#/components/Chip";
import { FormLayout } from "#/components/FormLayout";
import { FormSection } from "#/components/FormSection";
import { PageHeader } from "#/components/PageHeader";
import { ProfileForm } from "#/components/ProfileForm";
import { useAuth } from "#/hooks/useAuth";
import { useGroups } from "#/hooks/useGroups";
import { useDateFormatter } from "#/utils/date";

/**
 * Shown in place of every page while the signed-in user's profile check is due (#35), or
 * while their email address is blocked because emails to it bounce. Confirming saves the
 * profile, which ends the check and tries the address again, and the page they opened
 * appears.
 */
export function ProfileReview() {
	const { t } = useTranslation();
	const { user, logout, isLoggingOut } = useAuth();
	const { data: allGroups } = useGroups();
	const { formatDateOnly } = useDateFormatter();

	if (!user) return null;

	const groups = (allGroups ?? []).filter((g) => user.group_ids.includes(g.id));

	return (
		<FormLayout>
			<PageHeader
				title={t("tarkistaTietosi", "Tarkista tietosi")}
				subtitle={
					user.profile_reviewed_at
						? t(
								"tietosiTarkistettuViimeksi",
								"Tarkistit tietosi viimeksi {{date}}.",
								{ date: formatDateOnly(user.profile_reviewed_at) },
							)
						: undefined
				}
			/>
			{user.email_problem && (
				<Callout variant="danger">
					{t(
						"sahkopostiEiToimiKuvaus",
						"Sähköpostiisi {{email}} ei ole voitu toimittaa viestejä: vastaanottava palvelin ilmoitti, ettei osoitetta ole. Emme lähetä siihen varausviestejä ennen kuin korjaat osoitteen tai vahvistat, että se on oikein.",
						{ email: user.email },
					)}
				</Callout>
			)}
			<p className="text-sm text-stone-700 dark:text-stone-300">
				{t(
					"tarkistaTietosiKuvaus",
					"Pidämme käyttäjien yhteystiedot ajan tasalla. Tarkista alla olevat tiedot, korjaa tarvittaessa ja vahvista ne. Pääset sen jälkeen jatkamaan.",
				)}
			</p>

			<FormSection
				title={t("ryhmat", "Ryhmät")}
				description={t(
					"ryhmatKuvausTarkistus",
					"Ylläpitäjät hallitsevat ryhmiä. Jos ryhmäsi ovat väärin, ota yhteyttä ylläpitoon.",
				)}
			>
				<div className="flex flex-wrap gap-1 text-sm">
					{groups.length > 0
						? groups.map((group) => <Chip key={group.id}>{group.name}</Chip>)
						: t("eiRyhmaa", "Ei ryhmää")}
				</div>
			</FormSection>

			<ProfileForm
				submitLabel={t("vahvistaTiedot", "Vahvista tiedot")}
				secondaryAction={
					<Button
						type="button"
						variant="ghost"
						onClick={() => logout()}
						disabled={isLoggingOut}
						className="gap-2"
					>
						<LogOut size={16} aria-hidden="true" />
						<span>{t("kirjauduUlos", "Kirjaudu ulos")}</span>
					</Button>
				}
			/>
		</FormLayout>
	);
}
