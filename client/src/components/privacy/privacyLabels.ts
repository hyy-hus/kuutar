import type { TFunction } from "i18next";
import type { MentionSource } from "#/hooks/usePrivacy";

/** Where a person data mention was found, e.g. "Varaus" */
export function mentionSourceLabel(
	t: TFunction,
	source: MentionSource,
): string {
	switch (source) {
		case "reservation":
			return t("lahdeVaraus", "Varaus");
		case "reservation_feedback":
			return t("varauspalaute", "Varauspalaute");
		case "survey_response":
			return t("kyselyvastaus", "Kyselyvastaus");
		case "bug_report":
			return t("vikailmoitus", "Vikailmoitus");
		case "outlook_sync_log":
			return t("outlookSynkronointi", "Outlook-synkronointi");
	}
}

/** A stored field's name for people, e.g. `contact_email` → "Yhteyshenkilön sähköposti" */
export function fieldLabel(t: TFunction, field: string): string {
	switch (field) {
		case "title":
			return t("kenttaOtsikko", "Otsikko");
		case "description":
			return t("kenttaKuvausVanha", "Kuvaus (vanha muoto)");
		case "description_rich":
			return t("kenttaKuvaus", "Kuvaus");
		case "message_to_admins":
			return t("kenttaViestiYllapidolle", "Viesti ylläpidolle");
		case "admin_notes":
			return t("kenttaYllapidonMuistiinpanot", "Ylläpidon muistiinpanot");
		case "cancel_reason":
			return t("kenttaPeruutuksenSyy", "Peruutuksen syy");
		case "contact_person":
			return t("kenttaYhteyshenkilo", "Yhteyshenkilö");
		case "contact_email":
			return t("kenttaYhteyshenkilonSahkoposti", "Yhteyshenkilön sähköposti");
		case "contact_phone":
			return t("kenttaYhteyshenkilonPuhelin", "Yhteyshenkilön puhelin");
		case "issue_description":
			return t("kenttaOngelmat", "Ongelmat");
		case "damage_description":
			return t("kenttaVahingot", "Vahingot");
		case "comments":
			return t("kenttaKommentit", "Kommentit");
		case "feedback":
			return t("kenttaPalaute", "Palaute");
		case "suggestions":
			return t("kenttaEhdotukset", "Ehdotukset");
		case "message":
			return t("kenttaViesti", "Viesti");
		case "reply_email":
			return t("kenttaVastausosoite", "Vastausosoite");
		case "context":
			return t("kenttaTekniset", "Tekniset tiedot");
		case "subject":
			return t("kenttaAihe", "Aihe");
		case "detail":
			return t("kenttaLisatiedot", "Lisätiedot");
		default:
			return field;
	}
}
