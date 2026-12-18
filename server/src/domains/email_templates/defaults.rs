//! Built-in email templates, used until an admin saves their own version.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::models::EmailTemplateKey;
use crate::utils::rich_text::LocalizedRichText;

const RESERVATION_VARIABLES: [&str; 8] = [
    "app_name",
    "user_name",
    "title",
    "status",
    "contact_person",
    "occurrences",
    "reservation_url",
    "cancel_reason",
];

const USER_VARIABLES: [&str; 4] = ["app_name", "user_name", "email", "app_url"];

const FEEDBACK_VARIABLES: [&str; 5] = [
    "app_name",
    "user_name",
    "title",
    "occurrences",
    "feedback_url",
];

const REMINDER_VARIABLES: [&str; 5] = [
    "app_name",
    "user_name",
    "title",
    "occurrences",
    "reservation_url",
];

const INACTIVITY_VARIABLES: [&str; 5] = ["app_name", "user_name", "email", "app_url", "date"];

/// Placeholders that can be used in a template's subject and body.
pub fn variables(key: EmailTemplateKey) -> &'static [&'static str] {
    match key {
        EmailTemplateKey::UserWelcome => &USER_VARIABLES,
        EmailTemplateKey::ReservationFeedbackRequest => &FEEDBACK_VARIABLES,
        EmailTemplateKey::ReservationReminder => &REMINDER_VARIABLES,
        EmailTemplateKey::AccountInactivityWarning => &INACTIVITY_VARIABLES,
        _ => &RESERVATION_VARIABLES,
    }
}

fn text(value: &str) -> Value {
    json!({"type": "text", "text": value})
}

fn paragraph(value: &str) -> Value {
    json!({"type": "paragraph", "content": [text(value)]})
}

fn link_paragraph(label: &str) -> Value {
    json!({"type": "paragraph", "content": [{
        "type": "text",
        "text": label,
        "marks": [{"type": "link", "attrs": {"href": "{{reservation_url}}"}}]
    }]})
}

fn doc(intro: &str, link_label: &str) -> Value {
    json!({"type": "doc", "content": [
        paragraph("{{user_name}}"),
        paragraph(intro),
        paragraph("{{occurrences}}"),
        link_paragraph(link_label),
    ]})
}

pub fn default_subject(key: EmailTemplateKey) -> HashMap<String, String> {
    let pairs = match key {
        EmailTemplateKey::ReservationCreated => [
            ("fi", "Varaus vastaanotettu: {{title}}"),
            ("sv", "Bokning mottagen: {{title}}"),
            ("en", "Reservation received: {{title}}"),
        ],
        EmailTemplateKey::ReservationConfirmed => [
            ("fi", "Varaus vahvistettu: {{title}}"),
            ("sv", "Bokning bekräftad: {{title}}"),
            ("en", "Reservation confirmed: {{title}}"),
        ],
        EmailTemplateKey::ReservationCancelled => [
            ("fi", "Varaus peruttu: {{title}}"),
            ("sv", "Bokning avbokad: {{title}}"),
            ("en", "Reservation cancelled: {{title}}"),
        ],
        EmailTemplateKey::UserWelcome => [
            ("fi", "Tervetuloa palveluun {{app_name}}"),
            ("sv", "Välkommen till {{app_name}}"),
            ("en", "Welcome to {{app_name}}"),
        ],
        EmailTemplateKey::ReservationFeedbackRequest => [
            ("fi", "Miten varaus meni? {{title}}"),
            ("sv", "Hur gick bokningen? {{title}}"),
            ("en", "How did your booking go? {{title}}"),
        ],
        EmailTemplateKey::ReservationReminder => [
            ("fi", "Muistutus: {{title}} huomenna"),
            ("sv", "Påminnelse: {{title}} i morgon"),
            ("en", "Reminder: {{title}} tomorrow"),
        ],
        EmailTemplateKey::AccountInactivityWarning => [
            ("fi", "{{app_name}}: käyttäjätilisi anonymisoidaan {{date}}"),
            ("sv", "{{app_name}}: ditt konto anonymiseras {{date}}"),
            (
                "en",
                "{{app_name}}: your account will be anonymized on {{date}}",
            ),
        ],
    };
    pairs
        .into_iter()
        .map(|(lang, subject)| (lang.to_string(), subject.to_string()))
        .collect()
}

fn welcome_doc(greeting: &str, intro: &str, hint: &str, link_label: &str) -> Value {
    json!({"type": "doc", "content": [
        paragraph(greeting),
        paragraph(intro),
        paragraph(hint),
        {"type": "paragraph", "content": [{
            "type": "text",
            "text": link_label,
            "marks": [{"type": "link", "attrs": {"href": "{{app_url}}"}}]
        }]},
    ]})
}

fn welcome_body() -> LocalizedRichText {
    [
        (
            "fi",
            welcome_doc(
                "Tervetuloa!",
                "Käyttäjätilisi on luotu sähköpostiosoitteelle {{email}}.",
                "Voit kirjautua salasanalla tai sähköpostiisi lähetettävällä kertakäyttökoodilla.",
                "Avaa {{app_name}}",
            ),
        ),
        (
            "sv",
            welcome_doc(
                "Välkommen!",
                "Ditt konto har skapats för e-postadressen {{email}}.",
                "Du kan logga in med lösenord eller med en engångskod som skickas till din e-post.",
                "Öppna {{app_name}}",
            ),
        ),
        (
            "en",
            welcome_doc(
                "Welcome!",
                "Your account has been created for {{email}}.",
                "You can sign in with a password or with a one-time code sent to your email.",
                "Open {{app_name}}",
            ),
        ),
    ]
    .into_iter()
    .map(|(lang, document)| (lang.to_string(), document))
    .collect()
}

fn feedback_doc(greeting: &str, intro: &str, hint: &str, link_label: &str) -> Value {
    json!({"type": "doc", "content": [
        paragraph(greeting),
        paragraph(intro),
        paragraph("{{occurrences}}"),
        paragraph(hint),
        {"type": "paragraph", "content": [{
            "type": "text",
            "text": link_label,
            "marks": [{"type": "link", "attrs": {"href": "{{feedback_url}}"}}]
        }]},
    ]})
}

fn feedback_body() -> LocalizedRichText {
    [
        (
            "fi",
            feedback_doc(
                "Hei,",
                "Miten varauksesi {{title}} meni? Vastaaminen vie alle minuutin.",
                "Kerro myös, jos tilassa tai välineissä oli ongelmia tai jotain meni rikki, niin saamme ne korjattua.",
                "Anna palautetta",
            ),
        ),
        (
            "sv",
            feedback_doc(
                "Hej,",
                "Hur gick din bokning {{title}}? Det tar mindre än en minut att svara.",
                "Berätta också om det fanns problem med lokalen eller utrustningen eller om något gick sönder, så att vi kan åtgärda det.",
                "Ge respons",
            ),
        ),
        (
            "en",
            feedback_doc(
                "Hello,",
                "How did your booking {{title}} go? Answering takes less than a minute.",
                "Please also tell us if there were problems with the space or equipment, or if something broke, so we can fix it.",
                "Give feedback",
            ),
        ),
    ]
    .into_iter()
    .map(|(lang, document)| (lang.to_string(), document))
    .collect()
}

fn inactivity_body() -> LocalizedRichText {
    [
        (
            "fi",
            welcome_doc(
                "Hei {{user_name}},",
                "Et ole kirjautunut palveluun {{app_name}} lähes kolmeen vuoteen. Käyttämättömät käyttäjätilit anonymisoidaan tietosuojaselosteen mukaisesti, joten tilisi {{email}} anonymisoidaan {{date}}: nimesi, sähköpostiosoitteesi ja yhteystietosi poistetaan pysyvästi.",
                "Jos haluat säilyttää tilisi, kirjaudu sisään ennen sitä. Muuta sinun ei tarvitse tehdä.",
                "Kirjaudu palveluun {{app_name}}",
            ),
        ),
        (
            "sv",
            welcome_doc(
                "Hej {{user_name}},",
                "Du har inte loggat in i {{app_name}} på nästan tre år. Oanvända konton anonymiseras enligt dataskyddsbeskrivningen, så ditt konto {{email}} anonymiseras {{date}}: ditt namn, din e-postadress och dina kontaktuppgifter raderas permanent.",
                "Om du vill behålla ditt konto, logga in före det. Du behöver inte göra något annat.",
                "Logga in i {{app_name}}",
            ),
        ),
        (
            "en",
            welcome_doc(
                "Hello {{user_name}},",
                "You have not signed in to {{app_name}} for almost three years. Unused accounts are anonymized as described in the privacy notice, so your account {{email}} will be anonymized on {{date}}: your name, email address and contact details will be removed for good.",
                "If you want to keep your account, sign in before then. You don't need to do anything else.",
                "Sign in to {{app_name}}",
            ),
        ),
    ]
    .into_iter()
    .map(|(lang, document)| (lang.to_string(), document))
    .collect()
}

pub fn default_body(key: EmailTemplateKey) -> LocalizedRichText {
    if key == EmailTemplateKey::UserWelcome {
        return welcome_body();
    }
    if key == EmailTemplateKey::AccountInactivityWarning {
        return inactivity_body();
    }
    if key == EmailTemplateKey::ReservationFeedbackRequest {
        return feedback_body();
    }

    let entries = match key {
        EmailTemplateKey::ReservationCreated => [
            (
                "fi",
                "Hei,",
                "Olemme vastaanottaneet varauksesi {{title}}. Varaus odottaa hyväksyntää, ja saat vahvistuksen sähköpostitse, kun se on käsitelty.",
                "Näytä varaus",
            ),
            (
                "sv",
                "Hej,",
                "Vi har tagit emot din bokning {{title}}. Bokningen väntar på godkännande och du får en bekräftelse per e-post när den har behandlats.",
                "Visa bokning",
            ),
            (
                "en",
                "Hello,",
                "We have received your reservation {{title}}. It is awaiting approval, and you will receive an email once it has been processed.",
                "View reservation",
            ),
        ],
        EmailTemplateKey::ReservationConfirmed => [
            (
                "fi",
                "Hei,",
                "Varauksesi {{title}} on vahvistettu.",
                "Näytä varaus",
            ),
            (
                "sv",
                "Hej,",
                "Din bokning {{title}} har bekräftats.",
                "Visa bokning",
            ),
            (
                "en",
                "Hello,",
                "Your reservation {{title}} has been confirmed.",
                "View reservation",
            ),
        ],
        EmailTemplateKey::ReservationReminder => [
            (
                "fi",
                "Hei,",
                "Muistutus: varauksesi {{title}} on huomenna. Jos et tarvitsekaan varausta, peru se, jotta muut voivat käyttää tilaa.",
                "Näytä varaus",
            ),
            (
                "sv",
                "Hej,",
                "En påminnelse om att din bokning {{title}} är i morgon. Om du inte längre behöver bokningen, avboka den så att andra kan använda lokalen.",
                "Visa bokning",
            ),
            (
                "en",
                "Hello,",
                "A reminder that your booking {{title}} is tomorrow. If you no longer need it, please cancel it so others can use the space.",
                "View booking",
            ),
        ],
        EmailTemplateKey::ReservationCancelled => [
            (
                "fi",
                "Hei,",
                "Varauksesi {{title}} on peruttu.",
                "Näytä varaus",
            ),
            (
                "sv",
                "Hej,",
                "Din bokning {{title}} har avbokats.",
                "Visa bokning",
            ),
            (
                "en",
                "Hello,",
                "Your reservation {{title}} has been cancelled.",
                "View reservation",
            ),
        ],
        EmailTemplateKey::UserWelcome
        | EmailTemplateKey::ReservationFeedbackRequest
        | EmailTemplateKey::AccountInactivityWarning => {
            unreachable!("handled above")
        }
    };
    entries
        .into_iter()
        .map(|(lang, greeting, intro, link)| {
            let mut document = doc(intro, link);
            document["content"][0] = paragraph(greeting);
            if matches!(key, EmailTemplateKey::ReservationCancelled) {
                // Empty when no reason was given
                document["content"]
                    .as_array_mut()
                    .expect("doc content is an array")
                    .insert(2, paragraph("{{cancel_reason}}"));
            }
            (lang.to_string(), document)
        })
        .collect()
}
