/**
 * Readable labels for audit log events (#32), by method and route pattern. Sign-ins read
 * differently when they failed. Other writes get a label from their target type; anything else
 * falls back to the method and route.
 */

export interface AuditLabel {
	/** i18n key */
	key: string;
	/** Finnish default */
	fallback: string;
}

const BY_ROUTE: Record<string, AuditLabel> = {
	"POST /contracts/presign-upload": {
		key: "auditValmisteliLatauksen",
		fallback: "Valmisteli sopimustiedoston lähetyksen",
	},
	"POST /feedback/reservation-requests/{id}/dismiss": {
		key: "auditOhittiPalautepyynnon",
		fallback: "Ohitti palautepyynnön",
	},
	"POST /feedback/survey/dismiss": {
		key: "auditOhittiKyselyn",
		fallback: "Ohitti kyselyn",
	},
	"POST /reservable-blocks/{id}/split": {
		key: "auditMuuttiJaksonAikaa",
		fallback: "Muutti varattavan jakson yksittäistä aikaa",
	},
	"POST /restrictions/{id}/split": {
		key: "auditMuuttiRajoituksenAikaa",
		fallback: "Muutti rajoituksen yksittäistä aikaa",
	},
	"POST /auth/login|ok": {
		key: "auditKirjautui",
		fallback: "Kirjautui sisään",
	},
	"POST /auth/login|fail": {
		key: "auditKirjautuminenEpaonnistui",
		fallback: "Kirjautuminen epäonnistui",
	},
	"POST /auth/otp/verify|ok": {
		key: "auditKirjautuiKoodilla",
		fallback: "Kirjautui sisään koodilla",
	},
	"POST /auth/otp/verify|fail": {
		key: "auditKoodikirjautuminenEpaonnistui",
		fallback: "Kirjautuminen koodilla epäonnistui",
	},
	"POST /auth/otp/request": {
		key: "auditPyysiKoodin",
		fallback: "Pyysi kirjautumiskoodin",
	},
	"POST /auth/logout": {
		key: "auditKirjautuiUlos",
		fallback: "Kirjautui ulos",
	},
	"POST /auth/logout-others": {
		key: "auditKirjasiMuutUlos",
		fallback: "Kirjasi muut laitteet ulos",
	},
	"POST /auth/register": {
		key: "auditRekisteroityi",
		fallback: "Rekisteröityi",
	},
	"DELETE /auth/sessions/{session_id}": {
		key: "auditPaattiIstunnon",
		fallback: "Päätti istunnon",
	},
	"POST /auth/impersonate/{user_id}": {
		key: "auditAlkoiToimiaKayttajana",
		fallback: "Alkoi toimia käyttäjänä",
	},
	"POST /auth/impersonate/end": {
		key: "auditLopettiKayttajanaToimimisen",
		fallback: "Lopetti käyttäjänä toimimisen",
	},
	"POST /calendar/feed/reset": {
		key: "auditUusiKalenterilinkki",
		fallback: "Loi uuden kalenterilinkin",
	},
	"PATCH /users/me": {
		key: "auditMuokkasiOmiaTietoja",
		fallback: "Muokkasi omia tietojaan",
	},
	"DELETE /users/me": {
		key: "auditPoistiOmanTilin",
		fallback: "Poisti oman tilinsä",
	},
	"POST /users": { key: "auditLoiKayttajan", fallback: "Loi käyttäjän" },
	"PATCH /users/{id}": {
		key: "auditMuokkasiKayttajaa",
		fallback: "Muokkasi käyttäjää",
	},
	"DELETE /users/{id}": {
		key: "auditPoistiKayttajan",
		fallback: "Poisti käyttäjän",
	},
	"POST /users/{id}/profile-review": {
		key: "auditPyysiTarkistamaan",
		fallback: "Pyysi tarkistamaan tiedot",
	},
	"DELETE /users/{id}/sessions": {
		key: "auditPaattiKayttajanIstunnot",
		fallback: "Päätti käyttäjän istunnot",
	},
	"DELETE /users/{id}/sessions/{session_id}": {
		key: "auditPaattiKayttajanIstunnon",
		fallback: "Päätti käyttäjän istunnon",
	},
	"GET /users": {
		key: "auditKatsoiKayttajalistaa",
		fallback: "Katsoi käyttäjälistaa",
	},
	"GET /users/{id}": {
		key: "auditKatsoiKayttajaa",
		fallback: "Katsoi käyttäjän tietoja",
	},
	"GET /users/{id}/sessions": {
		key: "auditKatsoiIstuntoja",
		fallback: "Katsoi käyttäjän istuntoja",
	},
	"GET /people": { key: "auditHakiHenkiloita", fallback: "Haki henkilöitä" },
	"GET /people/{id}": {
		key: "auditKatsoiHenkiloa",
		fallback: "Katsoi henkilön sivua",
	},
	"GET /people/{id}/reservations": {
		key: "auditKatsoiHenkilonVarauksia",
		fallback: "Katsoi henkilön varauksia",
	},
	"POST /privacy/users/{id}/anonymize": {
		key: "auditAnonymisoi",
		fallback: "Anonymisoi henkilön",
	},
	"POST /privacy/clear-field": {
		key: "auditTyhjensiKentan",
		fallback: "Tyhjensi tallennetun kentän",
	},
	"GET /privacy/search": {
		key: "auditHakiHenkilotietoja",
		fallback: "Haki henkilötietoja",
	},
	"GET /privacy/users/{id}": {
		key: "auditKatsoiHenkilonKaikkiTiedot",
		fallback: "Katsoi henkilön kaikki tallennetut tiedot",
	},
	"GET /audit": { key: "auditKatsoiLokia", fallback: "Katsoi tapahtumalokia" },
	"GET /feedback/bug-reports": {
		key: "auditKatsoiPalautteita",
		fallback: "Katsoi palautteita",
	},
	"GET /feedback/reservations": {
		key: "auditKatsoiPalautteita",
		fallback: "Katsoi palautteita",
	},
	"GET /feedback/surveys": {
		key: "auditKatsoiPalautteita",
		fallback: "Katsoi palautteita",
	},
	"GET /feedback/bug-reports/{id}": {
		key: "auditKatsoiPalautteen",
		fallback: "Katsoi palautteen",
	},
	"GET /feedback/reservations/{id}": {
		key: "auditKatsoiPalautteen",
		fallback: "Katsoi palautteen",
	},
	"POST /reservations": {
		key: "auditTekiVarauksen",
		fallback: "Teki varauksen",
	},
	"PATCH /reservations/{id}": {
		key: "auditMuokkasiVarausta",
		fallback: "Muokkasi varausta",
	},
	"DELETE /reservations/{id}": {
		key: "auditPoistiVarauksen",
		fallback: "Poisti varauksen",
	},
	"POST /reservations/{id}/cancel": {
		key: "auditPeruiVarauksen",
		fallback: "Perui varauksen",
	},
	"POST /reservations/{id}/split": {
		key: "auditMuuttiYhtaAikaa",
		fallback: "Muutti varauksen yksittäistä aikaa",
	},
	"POST /reservations/batch-import": {
		key: "auditToiVarauksia",
		fallback: "Toi varauksia",
	},
	"PUT /settings/booking": {
		key: "auditMuuttiAsetuksia",
		fallback: "Muutti asetuksia",
	},
	"PUT /settings/profile": {
		key: "auditMuuttiAsetuksia",
		fallback: "Muutti asetuksia",
	},
	"PUT /feedback/settings": {
		key: "auditMuuttiAsetuksia",
		fallback: "Muutti asetuksia",
	},
	"POST /feedback/bug-reports": {
		key: "auditIlmoittiOngelmasta",
		fallback: "Ilmoitti ongelmasta",
	},
	"POST /feedback/survey": {
		key: "auditVastasiKyselyyn",
		fallback: "Vastasi kyselyyn",
	},
	"POST /feedback/reservation-requests/{id}": {
		key: "auditAntoiPalautetta",
		fallback: "Antoi palautetta varauksesta",
	},
	"POST /email/blocks/remove": {
		key: "auditPoistiSahkopostiEston",
		fallback: "Poisti sähköpostiosoitteen eston",
	},
	"POST /email/sync": {
		key: "auditHakiSahkopostienTilat",
		fallback: "Haki sähköpostien toimitustilat",
	},
	"POST /outlook-sync/run": {
		key: "auditAjoiOutlook",
		fallback: "Ajoi Outlook-synkronoinnin",
	},
	"POST /rounds/{id}/allocate": {
		key: "auditJakoiKierroksen",
		fallback: "Jakoi varauskierroksen ajat",
	},
	"POST /rounds/{id}/complete": {
		key: "auditPaattiKierroksen",
		fallback: "Päätti varauskierroksen",
	},
	"POST /email-templates/{key}/send-test": {
		key: "auditLahettiTestiviestin",
		fallback: "Lähetti testiviestin",
	},
};

type Verb = "Create" | "Edit" | "Delete";

const BY_TYPE: Record<string, Record<Verb, AuditLabel>> = {
	collections: {
		Create: { key: "auditCreateCollections", fallback: "Loi kokoelman" },
		Edit: { key: "auditEditCollections", fallback: "Muokkasi kokoelmaa" },
		Delete: { key: "auditDeleteCollections", fallback: "Poisti kokoelman" },
	},
	contracts: {
		Create: { key: "auditCreateContracts", fallback: "Lisäsi sopimuksen" },
		Edit: { key: "auditEditContracts", fallback: "Muokkasi sopimusta" },
		Delete: { key: "auditDeleteContracts", fallback: "Poisti sopimuksen" },
	},
	"email-templates": {
		Create: {
			key: "auditCreateEmailTemplates",
			fallback: "Muokkasi sähköpostipohjaa",
		},
		Edit: {
			key: "auditEditEmailTemplates",
			fallback: "Muokkasi sähköpostipohjaa",
		},
		Delete: {
			key: "auditDeleteEmailTemplates",
			fallback: "Palautti sähköpostipohjan oletukseksi",
		},
	},
	groups: {
		Create: { key: "auditCreateGroups", fallback: "Loi ryhmän" },
		Edit: { key: "auditEditGroups", fallback: "Muokkasi ryhmää" },
		Delete: { key: "auditDeleteGroups", fallback: "Poisti ryhmän" },
	},
	news: {
		Create: { key: "auditCreateNews", fallback: "Julkaisi tiedotteen" },
		Edit: { key: "auditEditNews", fallback: "Muokkasi tiedotetta" },
		Delete: { key: "auditDeleteNews", fallback: "Poisti tiedotteen" },
	},
	"reservable-blocks": {
		Create: {
			key: "auditCreateReservableBlocks",
			fallback: "Loi varattavan jakson",
		},
		Edit: {
			key: "auditEditReservableBlocks",
			fallback: "Muokkasi varattavaa jaksoa",
		},
		Delete: {
			key: "auditDeleteReservableBlocks",
			fallback: "Poisti varattavan jakson",
		},
	},
	resources: {
		Create: { key: "auditCreateResources", fallback: "Loi resurssin" },
		Edit: { key: "auditEditResources", fallback: "Muokkasi resurssia" },
		Delete: { key: "auditDeleteResources", fallback: "Poisti resurssin" },
	},
	restrictions: {
		Create: { key: "auditCreateRestrictions", fallback: "Loi rajoituksen" },
		Edit: { key: "auditEditRestrictions", fallback: "Muokkasi rajoitusta" },
		Delete: { key: "auditDeleteRestrictions", fallback: "Poisti rajoituksen" },
	},
	rounds: {
		Create: { key: "auditCreateRounds", fallback: "Loi varauskierroksen" },
		Edit: { key: "auditEditRounds", fallback: "Muokkasi varauskierrosta" },
		Delete: { key: "auditDeleteRounds", fallback: "Poisti varauskierroksen" },
	},
	feedback: {
		Create: { key: "auditCreateFeedback", fallback: "Lähetti palautetta" },
		Edit: { key: "auditEditFeedback", fallback: "Käsitteli palautetta" },
		Delete: { key: "auditDeleteFeedback", fallback: "Poisti palautetta" },
	},
};

const VERBS: Record<string, Verb> = {
	POST: "Create",
	PUT: "Edit",
	PATCH: "Edit",
	DELETE: "Delete",
};

/** Routes whose label depends on whether the request succeeded */
const BY_OUTCOME = new Set(["POST /auth/login", "POST /auth/otp/verify"]);

/** The label for an event, or null when only the method and route can describe it */
export function auditLabel(
	method: string,
	route: string,
	status: number,
): AuditLabel | null {
	const key = `${method} ${route}`;
	if (BY_OUTCOME.has(key)) {
		return BY_ROUTE[`${key}|${status < 400 ? "ok" : "fail"}`] ?? null;
	}
	const exact = BY_ROUTE[key];
	if (exact) return exact;
	const verb = VERBS[method];
	const type = route.split("/")[1] ?? "";
	return (verb && BY_TYPE[type]?.[verb]) || null;
}

export type AuditTargetRoute =
	| "/admin/users/$id"
	| "/people/$id"
	| "/reservations/$id"
	| "/resources/$id"
	| "/collections/$id"
	| "/admin/groups/$id"
	| "/admin/rounds/$id"
	| "/news/$id"
	| "/restrictions/$id"
	| "/reservable-blocks/$id";

/** Target types that have a page in the app, and its route */
export function auditTargetLink(
	type: string | null | undefined,
	id: string | null | undefined,
): { to: AuditTargetRoute; params: { id: string } } | null {
	if (!type || !id) return null;
	switch (type) {
		case "users":
			return { to: "/admin/users/$id", params: { id } };
		case "people":
			return { to: "/people/$id", params: { id } };
		case "reservations":
			return { to: "/reservations/$id", params: { id } };
		case "resources":
			return { to: "/resources/$id", params: { id } };
		case "collections":
			return { to: "/collections/$id", params: { id } };
		case "groups":
			return { to: "/admin/groups/$id", params: { id } };
		case "rounds":
			return { to: "/admin/rounds/$id", params: { id } };
		case "news":
			return { to: "/news/$id", params: { id } };
		case "restrictions":
			return { to: "/restrictions/$id", params: { id } };
		case "reservable-blocks":
			return { to: "/reservable-blocks/$id", params: { id } };
		default:
			return null;
	}
}
