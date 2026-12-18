import type { TFunction } from "i18next";

/** A readable name for an email kind (a template key, `sign_in_code` or `template_test`) */
export function emailKindLabel(t: TFunction, kind: string): string {
	switch (kind) {
		case "reservation_created":
			return t("emailVarausVastaanotettu", "Varaus vastaanotettu");
		case "reservation_confirmed":
			return t("emailVarausVahvistettu", "Varaus vahvistettu");
		case "reservation_cancelled":
			return t("emailVarausPeruttu", "Varaus peruttu");
		case "user_welcome":
			return t("emailTervetuloa", "Tervetuloa");
		case "reservation_feedback_request":
			return t("emailPalautepyynto", "Palautepyyntö");
		case "reservation_reminder":
			return t("emailMuistutus", "Muistutus");
		case "account_inactivity_warning":
			return t("emailKayttamatonTili", "Käyttämätön tili");
		case "sign_in_code":
			return t("emailKirjautumiskoodi", "Kirjautumiskoodi");
		case "template_test":
			return t("emailTestiviesti", "Testiviesti");
		default:
			return kind;
	}
}
