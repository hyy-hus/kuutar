//! Synthetic mock data for dev, e2e and screenshots.
//!
//! Everything here is fictional. Seeded users all use `@example.test` addresses, and every
//! group / collection / round / restriction / block / contract has a fixed name listed in
//! this file, so [`reset`] can remove exactly what the seeder created and nothing else.

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use chrono_tz::Europe::Helsinki;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub const MOCK_DOMAIN: &str = "example.test";
pub const ADMIN_EMAIL: &str = "admin@example.test";
pub const USER_EMAIL: &str = "user@example.test";
/// Moderates the Juhlatilat collection
pub const MODERATOR_EMAIL: &str = "moderator@example.test";

const GROUPS: &[&str] = &[
    "Hallinto (Admin Office)",
    "Kuutamo ry",
    "Revontuli ry",
    "Pohjantähti ry",
    "Myrsky ry",
    "Kielo ry",
    "Tuulikello ry",
    "Norrsken rf",
    "Lumikello ry",
    "Mosaic Society",
    "Polar Lights Club",
    "Henkilökunta (Staff)",
    "Ulkopuoliset (External)",
];

const COLLECTIONS: &[&str] = &[
    "Juhlatilat",
    "Kokoustilat",
    "Luentosalit",
    "Tekniikka",
    "Kalusto",
    "Sisäiset tilat",
];

const ROUNDS: &[&str] = &[
    "Syyslukukauden varausvuoro",
    "Kevätlukukauden varausvuoro",
    "Kesän varausvuoro",
];

const RESTRICTIONS: &[&str] = &["Joulusulku", "Salin 101 remontti"];
const BLOCKS: &[&str] = &["Salin 101 opetusajat"];
const CONTRACTS: &[&str] = &[
    "Yleiset käyttöehdot",
    "Juhlatilojen sopimus",
    "Vanha sopimus",
];

/// News titles (fi, sv, en). The Finnish title identifies seeded items for [`reset`].
const NEWS: &[(&str, &str, &str)] = &[
    (
        "Joulun aukioloajat",
        "Öppettider under julen",
        "Opening hours over Christmas",
    ),
    (
        "Kevään varauskierros avautuu",
        "Vårens bokningsomgång öppnar",
        "Spring reservation round opens",
    ),
    (
        "Kristallisalin remontti",
        "Renovering av Kristallsalen",
        "Kristallisali renovation",
    ),
    (
        "Kameroiden lainausohjeet päivitetty",
        "Nya anvisningar för kameralån",
        "Camera loan instructions updated",
    ),
    (
        "Kokoustilat järjestöille",
        "Mötesrum för föreningar",
        "Meeting rooms for organisations",
    ),
    (
        "Henkilökunnan tiedote",
        "Meddelande till personalen",
        "Notice to staff",
    ),
    (
        "Kirjautuminen sähköpostikoodilla",
        "Inloggning med e-postkod",
        "Signing in with an email code",
    ),
    (
        "Grillin käyttöohjeet",
        "Anvisningar för grillen",
        "How to use the grill",
    ),
    (
        "Peruutusehdot tarkentuvat",
        "Förtydligade avbokningsvillkor",
        "Clearer cancellation terms",
    ),
    (
        "Tervetuloa käyttämään varausjärjestelmää",
        "Välkommen till bokningssystemet",
        "Welcome to the booking system",
    ),
    (
        "Kesän aukioloajat",
        "Öppettider under sommaren",
        "Summer opening hours",
    ),
    (
        "Joulutauon varaukset",
        "Bokningar under jullovet",
        "Reservations over the holiday break",
    ),
];

const FIRST: &[&str] = &[
    "Aino", "Eemeli", "Siiri", "Oskar", "Helmi", "Veeti", "Aada", "Leo", "Ella", "Elias", "Venla",
    "Onni", "Emma", "Matias", "Ilona", "Niklas", "Linnea", "Aleksi", "Sofia", "Juho", "Alma",
    "Otto", "Nella", "Anton", "Pihla", "Viktor", "Saga", "Kasper", "Ida", "Rasmus", "Maja",
    "Johan", "Elsa", "Gustav", "Hilda", "Alva", "Noah", "Mia", "Lucas", "Olivia", "Emil", "Freja",
    "Tuomas", "Reetta", "Joonas", "Minna", "Antti", "Satu", "Petri", "Heidi", "Mikko", "Kaisa",
    "Ville", "Tiina", "Henrik", "Karin", "Samuel", "Nora", "Daniel", "Lotta",
];

const LAST: &[&str] = &[
    "Virtanen",
    "Korhonen",
    "Mäkelä",
    "Nieminen",
    "Hämäläinen",
    "Laine",
    "Heikkinen",
    "Koskinen",
    "Järvinen",
    "Lehtonen",
    "Saarinen",
    "Salminen",
    "Heinonen",
    "Niemi",
    "Kinnunen",
    "Turunen",
    "Salonen",
    "Rantanen",
    "Karjalainen",
    "Hiltunen",
    "Mattsson",
    "Lindqvist",
    "Eriksson",
    "Holm",
    "Lundberg",
    "Berg",
    "Nyman",
    "Wikström",
    "Sjöberg",
    "Ahlström",
    "Smith",
    "Taylor",
    "Brown",
    "Wilson",
    "Clark",
    "Walker",
    "Hall",
    "Young",
    "King",
    "Wright",
    "Aaltonen",
    "Ojala",
    "Kauppinen",
    "Rinne",
    "Vainio",
    "Peltola",
    "Suominen",
    "Räsänen",
    "Tikkanen",
    "Honkanen",
    "Kallio",
    "Lahtinen",
    "Mustonen",
    "Sirola",
    "Tuomi",
    "Halonen",
    "Pitkänen",
];

const TITLES: &[&str] = &[
    "Hallituksen kokous",
    "Sitsit",
    "Vuosijuhla",
    "Koulutus",
    "Kuoroharjoitus",
    "Elokuvailta",
    "Yleiskokous",
    "Työryhmän tapaaminen",
    "Pelituloilta",
    "Syysjuhla",
    "Workshop",
    "Board meeting",
    "Alumni evening",
    "Lautapeli-ilta",
    "Hackathon",
    "Kielikahvila",
    "Fuksiaiset",
    "Näytelmäharjoitus",
    "Valokuvakurssi",
    "Quiz night",
    "Toimikunnan kokous",
    "Jäsenilta",
    "Seminaari",
    "Tuutorikoulutus",
    "Pikkujoulut",
    "Vappukokous",
    "Bandikeikka",
    "Opintopiiri",
    "Ruotsinkurssi",
    "Talousryhmä",
];

const LONG_TITLE: &str = "Kansainvälisten opiskelijoiden ja yhteistyökumppanien vuosittainen \
    kauden päätösjuhla sekä palkintojenjako – erittäin pitkä otsikko rivityksen testaamiseen 🎉";

const CANCEL_REASONS: &[&str] = &[
    "Tapahtuma peruttu osallistujapulan vuoksi.",
    "Siirretään toiseen tilaan.",
    "Päällekkäinen varaus löytyi.",
    "Cancelled by the organiser.",
];

const DESCRIPTIONS: &[&str] = &[
    "Noin 30 osallistujaa. Tarvitsemme projektorin ja kahvitarjoilun.",
    "Kokous, jossa käsitellään syksyn budjettia.",
    "Open to all members. Please bring your own snacks.",
    "Pystytys alkaa tuntia aiemmin.",
    "Äänentoisto tarvitaan, bändi soittaa 20.00 alkaen.",
];

// ---------------------------------------------------------------------------------------------
// Options and RNG
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Prod,
}

pub struct MockOptions {
    pub seed: u64,
    pub size: Size,
    /// "Today" for the dataset. Dates are generated relative to this day.
    pub anchor: NaiveDate,
    /// Argon2 hash of the shared dev password used by every mock user.
    pub password_hash: String,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub groups: usize,
    pub users: usize,
    pub resources: usize,
    pub reservations: usize,
    pub occurrences: usize,
    pub rounds: usize,
    pub news: usize,
    pub bug_reports: usize,
    pub survey_responses: usize,
    pub reservation_feedback: usize,
    pub reminders: usize,
    pub audit_events: usize,
    pub email_log: usize,
}

/// SplitMix64. Small, deterministic and independent of the `rand` crate's API.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// Uniform in `[lo, hi)`.
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo) as u64) as i64
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

// ---------------------------------------------------------------------------------------------
// Time helpers
// ---------------------------------------------------------------------------------------------

type Dt = DateTime<Utc>;

fn hel(d: NaiveDate, h: u32, m: u32) -> Dt {
    let naive = d.and_hms_opt(h, m, 0).expect("valid time");
    Helsinki
        .from_local_datetime(&naive)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&naive))
}

fn add_months(d: NaiveDate, n: u32) -> NaiveDate {
    d.checked_add_months(chrono::Months::new(n))
        .expect("date in range")
}

fn rrule_string(d: NaiveDate, h: u32, m: u32, interval: i64, count: i64) -> String {
    format!(
        "DTSTART;TZID=Europe/Helsinki:{}T{:02}{:02}00\nRRULE:FREQ=WEEKLY;INTERVAL={};COUNT={}",
        d.format("%Y%m%d"),
        h,
        m,
        interval,
        count
    )
}

fn overlaps(busy: &[(Dt, Dt)], s: Dt, e: Dt) -> bool {
    busy.iter().any(|&(bs, be)| bs < e && be > s)
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'ä' | 'å' => 'a',
            'ö' => 'o',
            'é' => 'e',
            _ => c,
        })
        .collect()
}

fn doc(text: &str) -> Value {
    json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn i18n_doc(text: &str) -> Value {
    json!({ "fi": doc(text) })
}

// ---------------------------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------------------------

struct UserRec {
    id: Uuid,
    group_id: Uuid,
    admin: bool,
    contact: Option<(String, String, String)>,
}

struct ResRec {
    id: Uuid,
    collection: usize,
    allow_recurring: bool,
    blocks_only: bool,
    /// Non-empty means only these groups may reserve (or even see) the resource.
    allowed_groups: Vec<Uuid>,
    auto_confirm: bool,
    min_minutes: Option<i64>,
    max_minutes: Option<i64>,
    default_minutes: Option<i64>,
    reservable_until: Option<Dt>,
    contract: Option<Uuid>,
}

struct NewResv {
    user_id: Uuid,
    title: String,
    description: Option<String>,
    description_rich: Option<Value>,
    rrule: Option<String>,
    status: &'static str,
    admin_notes: Option<String>,
    message_to_admins: Option<String>,
    contact: Option<(String, String, String)>,
    contract_id: Option<Uuid>,
    cancelled: Option<(Dt, Uuid, String)>,
    source: &'static str,
    ical_uid: Option<String>,
    round: Option<(Uuid, i32)>,
    created_at: Dt,
    /// When a request that waited as pending was decided; `None` means it got its status on
    /// creation. Feeds the approval-time statistics.
    decided_at: Option<Dt>,
    occurrences: Vec<(Uuid, Dt, Dt)>,
}

impl NewResv {
    fn simple(user_id: Uuid, title: String, status: &'static str, created_at: Dt) -> Self {
        Self {
            user_id,
            title,
            description: None,
            description_rich: None,
            rrule: None,
            status,
            admin_notes: None,
            message_to_admins: None,
            contact: None,
            contract_id: None,
            cancelled: None,
            source: "kuutar",
            ical_uid: None,
            round: None,
            created_at,
            decided_at: None,
            occurrences: vec![],
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Reset
// ---------------------------------------------------------------------------------------------

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Removes exactly the rows the seeder creates (identified by `@example.test` emails and the
/// fixed names above). Rows from anywhere else are never touched.
pub async fn reset(pool: &PgPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    let like = format!("%@{MOCK_DOMAIN}");
    let steps: Vec<(&str, Vec<String>)> = vec![
        (
            "DELETE FROM reservations WHERE user_id IN (SELECT id FROM users WHERE email LIKE $1)",
            vec![like.clone()],
        ),
        (
            "DELETE FROM outlook_sync_log WHERE graph_message_id LIKE 'mock-%'",
            vec![],
        ),
        // Anonymized mock bookings belong to the shared placeholder account; they are the
        // placeholder's bookings on the mock resources
        (
            "DELETE FROM reservations WHERE user_id = $1::uuid AND id IN ( \
             SELECT o.reservation_id FROM occurrences o \
             JOIN resources r ON r.id = o.resource_id \
             JOIN collections c ON c.id = r.collection_id \
             WHERE c.name = ANY(string_to_array($2, '\u{1f}')))",
            vec![
                crate::domains::privacy::retention::PLACEHOLDER_USER_ID.to_string(),
                COLLECTIONS.join("\u{1f}"),
            ],
        ),
    ];
    for (sql, binds) in steps {
        let mut q = sqlx::query(sql);
        for b in &binds {
            q = q.bind(b);
        }
        q.execute(&mut *tx).await?;
    }
    // Every mock email went to a mock address
    sqlx::query("DELETE FROM email_log WHERE recipient LIKE $1")
        .bind(format!("%{MOCK_DOMAIN}"))
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM email_blocks WHERE email LIKE $1")
        .bind(format!("%{MOCK_DOMAIN}"))
        .execute(&mut *tx)
        .await?;
    // Audit events keep no link to their users; the mock ones come from 192.0.2.0/24
    sqlx::query("DELETE FROM audit_events WHERE ip LIKE '192.0.2.%'")
        .execute(&mut *tx)
        .await?;
    // Survey answers outlive their user (as anonymous), so remove them before the users
    sqlx::query(
        "DELETE FROM survey_responses WHERE user_id IN (SELECT id FROM users WHERE email LIKE $1)",
    )
    .bind(&like)
    .execute(&mut *tx)
    .await?;
    // Bug reports keep their row when the user is deleted, so they carry a marker instead
    sqlx::query("DELETE FROM bug_reports WHERE context->>'seed' = 'mock'")
        .execute(&mut *tx)
        .await?;
    let news_titles: Vec<String> = NEWS.iter().map(|(fi, _, _)| fi.to_string()).collect();
    sqlx::query("DELETE FROM news WHERE title->>'fi' = ANY($1)")
        .bind(news_titles)
        .execute(&mut *tx)
        .await?;
    let by_names: &[(&str, &[&str])] = &[
        (
            "DELETE FROM reservation_rounds WHERE name = ANY($1)",
            ROUNDS,
        ),
        (
            "DELETE FROM restrictions WHERE title = ANY($1)",
            RESTRICTIONS,
        ),
        (
            "DELETE FROM reservable_blocks WHERE title = ANY($1)",
            BLOCKS,
        ),
        (
            "DELETE FROM contracts WHERE title->>'fi' = ANY($1)",
            CONTRACTS,
        ),
        ("DELETE FROM collections WHERE name = ANY($1)", COLLECTIONS),
    ];
    for (sql, list) in by_names {
        sqlx::query(*sql)
            .bind(names(list))
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM users WHERE email LIKE $1")
        .bind(&like)
        .execute(&mut *tx)
        .await?;
    // The placeholder account goes too once no booking is left on it (deleting it would take
    // its bookings with it)
    sqlx::query(
        "DELETE FROM users WHERE id = $1 \
         AND NOT EXISTS (SELECT 1 FROM reservations WHERE user_id = $1)",
    )
    .bind(crate::domains::privacy::retention::PLACEHOLDER_USER_ID)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM groups WHERE name = ANY($1)")
        .bind(names(GROUPS))
        .execute(&mut *tx)
        .await?;
    // The seeder set the default booking window and switched reminders on; back to no limit
    // and off
    sqlx::query(
        "UPDATE booking_settings SET booking_window_type = 'none', booking_window_days = NULL, \
         booking_window_months = NULL, booking_window_open_day = NULL, \
         booking_window_open_time = NULL, booking_window_until = NULL, \
         reminders_enabled = FALSE, updated_at = NOW()",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Seeding
// ---------------------------------------------------------------------------------------------

pub async fn seed(pool: &PgPool, opts: &MockOptions) -> Result<Summary> {
    let already: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email LIKE $1)")
            .bind(format!("%@{MOCK_DOMAIN}"))
            .fetch_one(pool)
            .await?;
    if already {
        bail!("Mock data already present. Re-run with --reset to replace it.");
    }

    let mut rng = Rng(opts.seed);
    let mut tx = pool.begin().await?;
    let mut summary = Summary::default();
    let prod = opts.size == Size::Prod;

    let month_start = opts.anchor.with_day(1).expect("first of month");
    let now = hel(opts.anchor, 12, 0);

    // --- Groups ---------------------------------------------------------------------------
    let mut group_ids = vec![];
    for (i, name) in GROUPS.iter().enumerate() {
        let desc = (i % 3 == 0).then(|| i18n_doc("Esimerkkiryhmä testidataa varten."));
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO groups (name, description) VALUES ($1, $2) RETURNING id",
        )
        .bind(name)
        .bind(desc)
        .fetch_one(&mut *tx)
        .await?;
        group_ids.push(id);
    }
    summary.groups = group_ids.len();
    let admin_group = group_ids[0];
    let staff_group = group_ids[11];
    let external_group = group_ids[12];
    // Regular groups that book the most.
    let org_groups = &group_ids[1..11];

    // --- Users ----------------------------------------------------------------------------
    let user_total = if prod { 235 } else { 24 };
    let mut users: Vec<UserRec> = vec![];
    let mut seen = std::collections::HashSet::new();
    for i in 0..user_total {
        let (name, email, admin, group_id) = match i {
            0 => (
                "Dev Admin".to_string(),
                ADMIN_EMAIL.to_string(),
                true,
                admin_group,
            ),
            1 => (
                "Dev User".to_string(),
                USER_EMAIL.to_string(),
                false,
                org_groups[0],
            ),
            2 | 3 => {
                let n = format!("{} {}", rng.pick(FIRST), rng.pick(LAST));
                (n, format!("staff{i}@{MOCK_DOMAIN}"), true, admin_group)
            }
            _ => {
                let (f, l) = (*rng.pick(FIRST), *rng.pick(LAST));
                let mut email = format!("{}.{}@{MOCK_DOMAIN}", fold(f), fold(l));
                if !seen.insert(email.clone()) {
                    email = format!("{}.{}{i}@{MOCK_DOMAIN}", fold(f), fold(l));
                    seen.insert(email.clone());
                }
                let g = match rng.below(20) {
                    0 => staff_group,
                    1 => external_group,
                    _ => *rng.pick(org_groups),
                };
                (format!("{f} {l}"), email, false, g)
            }
        };
        seen.insert(email.clone());
        let language = match rng.below(100) {
            0..=69 => "fi",
            70..=81 => "sv",
            _ => "en",
        };
        let contact = rng.chance(60).then(|| {
            (
                name.clone(),
                email.clone(),
                format!("+358 40 555 {:04}", rng.below(10_000)),
            )
        });
        // Last profile check (#35): the dev accounts are always up to date; a few others never
        // checked theirs or checked it more than a year ago, so they are asked to check it
        let reviewed_at = match i {
            0..=3 => Some(now),
            _ if i % 25 == 7 => None,
            _ if i % 25 == 19 => Some(now - Duration::days(400 + i as i64)),
            _ => Some(now - Duration::days(i as i64 * 7 % 330)),
        };
        // Last sign-in: within the last half year for most. Two old accounts have not signed in
        // for almost three years: one was warned 20 days ago and is anonymized in ten days,
        // the other is warned in ten days (privacy notice, section 6).
        let three_years = Duration::days(3 * 365);
        let (created_at, last_seen_at, warned_at) = if i == user_total - 2 {
            let seen = now - three_years + Duration::days(10);
            (
                seen - Duration::days(200),
                seen,
                Some(now - Duration::days(20)),
            )
        } else if i == user_total - 3 {
            let seen = now - three_years + Duration::days(40);
            (seen - Duration::days(300), seen, None)
        } else {
            // Accounts predate the seeded news, so news counts as unread for them
            let created = now - Duration::days(400 - i as i64 % 300);
            let seen = match i {
                0..=3 => now,
                _ => now - Duration::days(i as i64 * 5 % 200),
            };
            (created, seen, None)
        };
        let id: Uuid = sqlx::query_scalar(
            "WITH u AS (INSERT INTO users (email, password_hash, role, name, default_contact_person, \
             default_contact_email, default_contact_phone, language, created_at, \
             profile_reviewed_at, last_seen_at, inactivity_warned_at) \
             VALUES ($2, $3, $4::text::user_role, $5, $6, $7, $8, $9, $10, $11, $12, $13) \
             RETURNING id), \
             m AS (INSERT INTO user_groups (user_id, group_id) SELECT id, $1 FROM u) \
             SELECT id FROM u",
        )
        .bind(group_id)
        .bind(&email)
        .bind(&opts.password_hash)
        .bind(if admin { "admin" } else { "user" })
        .bind(&name)
        .bind(contact.as_ref().map(|c| c.0.clone()))
        .bind(contact.as_ref().map(|c| c.1.clone()))
        .bind(contact.as_ref().map(|c| c.2.clone()))
        .bind(language)
        .bind(created_at)
        .bind(reviewed_at)
        .bind(last_seen_at)
        .bind(warned_at)
        .fetch_one(&mut *tx)
        .await?;
        users.push(UserRec {
            id,
            group_id,
            admin,
            contact,
        });
    }
    summary.users = users.len();

    // Calendar feeds (#31): the dev user and every 15th other user subscribed to theirs.
    // Fixed tokens keep the dataset (and the Omat tiedot screenshot) the same between runs.
    for (i, user) in users.iter().enumerate() {
        if i == 1 || (i >= 4 && i % 15 == 0) {
            sqlx::query("INSERT INTO calendar_feeds (user_id, token) VALUES ($1, $2)")
                .bind(user.id)
                .bind(format!("mock-calendar-feed-{i:03}"))
                .execute(&mut *tx)
                .await?;
        }
    }
    let admin_id = users[0].id;

    // Groups are tags: every tenth ordinary user is also in the next organisation group.
    // Chosen by position, so the dataset stays the same.
    for (i, user) in users.iter().enumerate().skip(4) {
        if i % 10 == 0 {
            let next = org_groups[(i / 10) % org_groups.len()];
            if next != user.group_id {
                sqlx::query("INSERT INTO user_groups (user_id, group_id) VALUES ($1, $2)")
                    .bind(user.id)
                    .bind(next)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    // And one account in no group at all, with no reservations of its own
    sqlx::query(
        "INSERT INTO users (email, password_hash, role, name, language, profile_reviewed_at) \
         VALUES ($1, $2, 'user', 'Ryhmätön Käyttäjä', 'fi', $3)",
    )
    .bind(format!("ryhmaton@{MOCK_DOMAIN}"))
    .bind(&opts.password_hash)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    // --- Collections ----------------------------------------------------------------------
    let collection_icons = ["party", "meeting", "lecture", "projector", "truck", "lab"];
    let mut collection_ids = vec![];
    for (i, name) in COLLECTIONS.iter().enumerate() {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO collections (name, description, icon) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(name)
        .bind(
            (i % 2 == 0)
                .then(|| i18n_doc("Kokoelman kuvaus: vuokrattavat kohteet ja käyttöohjeet.")),
        )
        .bind(collection_icons[i])
        .fetch_one(&mut *tx)
        .await?;
        collection_ids.push(id);
    }

    // --- Contracts ------------------------------------------------------------------------
    let mut contract_ids = vec![];
    for (i, title) in CONTRACTS.iter().enumerate() {
        // The PDFs do not exist in S3: the keys are placeholders.
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO contracts (title, s3_key, file_name, is_global, is_active) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(json!({"fi": title, "en": format!("Mock contract {i}")}))
        .bind(
            json!({"fi": format!("mock/sopimus-{i}.pdf"), "en": format!("mock/contract-{i}.pdf")}),
        )
        .bind(json!({"fi": format!("sopimus-{i}.pdf"), "en": format!("contract-{i}.pdf")}))
        .bind(i == 0)
        .bind(i != 2)
        .fetch_one(&mut *tx)
        .await?;
        contract_ids.push(id);
    }

    // --- Resources ------------------------------------------------------------------------
    // (collection, name, color, flags)
    #[derive(Clone)]
    struct Spec {
        c: usize,
        name: &'static str,
        color: Option<&'static str>,
        recurring: bool,
        public: bool,
        blocks_only: bool,
        restricted: bool,
        visibility: bool,
        auto_confirm: bool,
        durations: Option<(i32, i32, i32)>,
        until_days: Option<i64>,
        outlook: Option<&'static str>,
        party_contract: bool,
    }
    let base = Spec {
        c: 0,
        name: "",
        color: None,
        recurring: true,
        public: true,
        blocks_only: false,
        restricted: false,
        visibility: false,
        auto_confirm: false,
        durations: None,
        until_days: None,
        outlook: None,
        party_contract: false,
    };
    let specs = vec![
        Spec {
            c: 0,
            name: "Kristallisali",
            color: Some("violet"),
            party_contract: true,
            outlook: Some("kristallisali@example.test"),
            ..base_clone(&base)
        },
        Spec {
            c: 0,
            name: "Pieni sali",
            color: Some("pink"),
            restricted: true,
            party_contract: true,
            ..base_clone(&base)
        },
        Spec {
            c: 0,
            name: "Terassi",
            color: Some("#e11d48"),
            recurring: false,
            party_contract: true,
            ..base_clone(&base)
        },
        Spec {
            c: 1,
            name: "Neuvotteluhuone A",
            color: Some("sky"),
            outlook: Some("neuvotteluhuone-a@example.test"),
            ..base_clone(&base)
        },
        Spec {
            c: 1,
            name: "Neuvotteluhuone B",
            color: Some("teal"),
            ..base_clone(&base)
        },
        Spec {
            c: 1,
            name: "Kabinetti",
            color: Some("emerald"),
            auto_confirm: true,
            durations: Some((30, 60, 120)),
            ..base_clone(&base)
        },
        Spec {
            c: 2,
            name: "Sali 101",
            color: Some("blue"),
            blocks_only: true,
            ..base_clone(&base)
        },
        Spec {
            c: 2,
            name: "Sali 102",
            color: Some("lime"),
            ..base_clone(&base)
        },
        Spec {
            c: 2,
            name: "Atrium",
            color: Some("#0ea5e9"),
            visibility: true,
            ..base_clone(&base)
        },
        Spec {
            c: 3,
            name: "Projektori",
            color: Some("amber"),
            recurring: false,
            durations: Some((60, 240, 1440)),
            ..base_clone(&base)
        },
        Spec {
            c: 3,
            name: "Äänentoisto",
            color: Some("orange"),
            restricted: true,
            recurring: false,
            ..base_clone(&base)
        },
        Spec {
            c: 3,
            name: "Kamera",
            color: None,
            auto_confirm: true,
            recurring: false,
            ..base_clone(&base)
        },
        Spec {
            c: 4,
            name: "Pakettiauto",
            color: Some("red"),
            until_days: Some(75),
            durations: Some((120, 240, 2880)),
            recurring: false,
            ..base_clone(&base)
        },
        Spec {
            c: 4,
            name: "Teltta",
            color: Some("#16a34a"),
            recurring: false,
            ..base_clone(&base)
        },
        Spec {
            c: 4,
            name: "Grilli",
            color: Some("orange"),
            recurring: false,
            auto_confirm: true,
            ..base_clone(&base)
        },
        Spec {
            c: 5,
            name: "Sisäinen studio",
            color: Some("violet"),
            public: false,
            visibility: true,
            ..base_clone(&base)
        },
    ];

    let mut resources: Vec<ResRec> = vec![];
    let mut restricted_pool: Vec<Uuid> = org_groups[..3].to_vec();
    restricted_pool.push(admin_group);
    for s in &specs {
        let until = s
            .until_days
            .map(|d| hel(opts.anchor + Duration::days(d), 23, 59));
        let (min, def, max) = match s.durations {
            Some((a, b, c)) => (Some(a), Some(b), Some(c)),
            None => (None, None, None),
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO resources (collection_id, name, description, allow_recurring, is_public, \
             blocks_only, reservation_restricted, auto_confirm, \
             booking_window_type, booking_window_until, \
             min_duration_minutes, default_duration_minutes, max_duration_minutes, color, outlook_email) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) RETURNING id",
        )
        .bind(collection_ids[s.c])
        .bind(s.name)
        .bind(i18n_doc("Esimerkkikohde. Kapasiteetti ja varusteet kuvataan tässä."))
        .bind(s.recurring)
        .bind(s.public)
        .bind(s.blocks_only)
        .bind(s.restricted)
        .bind(s.auto_confirm)
        // A last date is a booking window of its own (bookable through that day)
        .bind(if until.is_some() { "until" } else { "default" })
        .bind(s.until_days.map(|d| opts.anchor + Duration::days(d)))
        .bind(min)
        .bind(def)
        .bind(max)
        .bind(s.color)
        .bind(s.outlook)
        .fetch_one(&mut *tx)
        .await?;

        let mut allowed = vec![];
        if s.restricted {
            for g in &restricted_pool {
                sqlx::query("INSERT INTO resource_groups (resource_id, group_id) VALUES ($1,$2)")
                    .bind(id)
                    .bind(g)
                    .execute(&mut *tx)
                    .await?;
            }
            allowed = restricted_pool.clone();
        }
        if s.visibility {
            let vis: Vec<Uuid> = vec![org_groups[1], org_groups[2], org_groups[3], admin_group];
            for g in &vis {
                sqlx::query(
                    "INSERT INTO resource_visibility_groups (resource_id, group_id) VALUES ($1,$2)",
                )
                .bind(id)
                .bind(g)
                .execute(&mut *tx)
                .await?;
            }
            allowed = vis;
        }
        if s.auto_confirm && s.name == "Kabinetti" {
            for g in [org_groups[0], org_groups[1], staff_group] {
                sqlx::query("INSERT INTO resource_auto_confirm_groups (resource_id, group_id) VALUES ($1,$2)")
                    .bind(id)
                    .bind(g)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        let mut contract = None;
        if s.party_contract {
            sqlx::query("INSERT INTO resource_contracts (resource_id, contract_id) VALUES ($1,$2)")
                .bind(id)
                .bind(contract_ids[1])
                .execute(&mut *tx)
                .await?;
            contract = Some(contract_ids[1]);
        }
        resources.push(ResRec {
            id,
            collection: s.c,
            allow_recurring: s.recurring,
            blocks_only: s.blocks_only,
            allowed_groups: allowed,
            auto_confirm: s.auto_confirm,
            min_minutes: min.map(i64::from),
            max_minutes: max.map(i64::from),
            default_minutes: def.map(i64::from),
            reservable_until: until,
            contract,
        });
    }
    summary.resources = resources.len();
    let idx = |name: &str| {
        specs
            .iter()
            .position(|s| s.name == name)
            .expect("known resource")
    };

    // --- Moderators ----------------------------------------------------------------------
    // moderator@example.test decides the party venues (the whole Juhlatilat collection), and the
    // staff group the projector. Added outside the random user loop to keep the rest stable.
    let moderator_id: Uuid = sqlx::query_scalar(
        "WITH u AS (INSERT INTO users (email, password_hash, role, name, language, \
         profile_reviewed_at) \
         VALUES ($2, $3, 'user', 'Dev Moderator', 'fi', $4) RETURNING id), \
         m AS (INSERT INTO user_groups (user_id, group_id) SELECT id, $1 FROM u) \
         SELECT id FROM u",
    )
    .bind(staff_group)
    .bind(MODERATOR_EMAIL)
    .bind(&opts.password_hash)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO moderators (collection_id, user_id) VALUES ($1, $2)")
        .bind(collection_ids[0])
        .bind(moderator_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO moderators (resource_id, group_id) \
         SELECT id, $2 FROM resources WHERE name = 'Projektori' AND collection_id = ANY($1)",
    )
    .bind(&collection_ids)
    .bind(staff_group)
    .execute(&mut *tx)
    .await?;

    // --- Booking windows ------------------------------------------------------------------
    // By default two months are open and the next month opens on the 1st at 09:00. The
    // projector follows a rolling two weeks instead, and the tent has no window at all.
    sqlx::query(
        "UPDATE booking_settings SET booking_window_type = 'steps', booking_window_months = 2, \
         booking_window_open_day = 1, booking_window_open_time = '09:00', updated_at = NOW()",
    )
    .execute(&mut *tx)
    .await?;
    for (name, sql) in [
        (
            "Projektori",
            "UPDATE resources SET booking_window_type = 'rolling', booking_window_days = 14 \
             WHERE name = $1 AND collection_id = ANY($2)",
        ),
        (
            "Teltta",
            "UPDATE resources SET booking_window_type = 'none' \
             WHERE name = $1 AND collection_id = ANY($2)",
        ),
    ] {
        sqlx::query(sql)
            .bind(name)
            .bind(&collection_ids)
            .execute(&mut *tx)
            .await?;
    }

    // --- Reminder emails -----------------------------------------------------------------
    // On system-wide, but not for the tent, whose bookings are arranged in person
    sqlx::query("UPDATE booking_settings SET reminders_enabled = TRUE, updated_at = NOW()")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE resources SET reminders = 'off' WHERE name = 'Teltta' AND collection_id = ANY($1)",
    )
    .bind(&collection_ids)
    .execute(&mut *tx)
    .await?;

    // --- Restrictions and reservable blocks -----------------------------------------------
    // Global blackout around Christmas, exempting the admin office group.
    let xmas = NaiveDate::from_ymd_opt(opts.anchor.year(), 12, 24).expect("valid date");
    let restr_id: Uuid = sqlx::query_scalar(
        "INSERT INTO restrictions (title, description) VALUES ($1, $2) RETURNING id",
    )
    .bind(RESTRICTIONS[0])
    .bind("Tilat suljettu joulun ajaksi.")
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO restriction_occurrences (restriction_id, resource_id, start_time, end_time) VALUES ($1, NULL, $2, $3)")
        .bind(restr_id)
        .bind(hel(xmas, 0, 0))
        .bind(hel(xmas + Duration::days(3), 0, 0))
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO restriction_exemptions (restriction_id, group_id) VALUES ($1, $2)")
        .bind(restr_id)
        .bind(admin_group)
        .execute(&mut *tx)
        .await?;
    // Resource-specific renovation, starting right after the anchor day.
    let renov: Uuid = sqlx::query_scalar(
        "INSERT INTO restrictions (title, description) VALUES ($1, $2) RETURNING id",
    )
    .bind(RESTRICTIONS[1])
    .bind("Remontti: sali ei käytettävissä.")
    .fetch_one(&mut *tx)
    .await?;
    let renov_start = month_start + Duration::days(40);
    sqlx::query("INSERT INTO restriction_occurrences (restriction_id, resource_id, start_time, end_time) VALUES ($1, $2, $3, $4)")
        .bind(renov)
        .bind(resources[idx("Sali 101")].id)
        .bind(hel(renov_start, 0, 0))
        .bind(hel(renov_start + Duration::days(7), 0, 0))
        .execute(&mut *tx)
        .await?;

    // Weekday teaching hours: the only times Sali 101 (blocks_only) can be reserved.
    let block_id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservable_blocks (title, description, rrule) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(BLOCKS[0])
    .bind("Arkisin klo 8-18.")
    .bind(format!(
        "DTSTART;TZID=Europe/Helsinki:{}T080000\nRRULE:FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR;UNTIL={}T235959Z",
        (month_start - Duration::days(30)).format("%Y%m%d"),
        (month_start + Duration::days(120)).format("%Y%m%d"),
    ))
    .fetch_one(&mut *tx)
    .await?;
    let mut d = month_start - Duration::days(30);
    while d <= month_start + Duration::days(120) {
        if d.weekday().number_from_monday() <= 5 {
            sqlx::query("INSERT INTO reservable_block_occurrences (block_id, resource_id, start_time, end_time) VALUES ($1,$2,$3,$4)")
                .bind(block_id)
                .bind(resources[idx("Sali 101")].id)
                .bind(hel(d, 8, 0))
                .bind(hel(d, 18, 0))
                .execute(&mut *tx)
                .await?;
        }
        d += Duration::days(1);
    }

    // --- Rounds ---------------------------------------------------------------------------
    let round_res = [idx("Sali 102"), idx("Neuvotteluhuone A")];
    let next_month = add_months(month_start, 1);
    let round_defs: [(&str, NaiveDate, NaiveDate, NaiveDate, NaiveDate, &str); 3] = [
        (
            ROUNDS[0],
            opts.anchor - Duration::days(75),
            opts.anchor - Duration::days(60),
            opts.anchor - Duration::days(45),
            opts.anchor - Duration::days(14),
            "completed",
        ),
        (
            ROUNDS[1],
            opts.anchor - Duration::days(7),
            opts.anchor + Duration::days(10),
            next_month,
            add_months(next_month, 3),
            "active",
        ),
        (
            ROUNDS[2],
            opts.anchor + Duration::days(20),
            opts.anchor + Duration::days(40),
            add_months(next_month, 4),
            add_months(next_month, 7),
            "active",
        ),
    ];
    let mut round_ids = vec![];
    for (name, open, close, from, to, status) in round_defs {
        let completed = status == "completed";
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO reservation_rounds (name, description, applications_open_at, applications_close_at, \
             period_start, period_end, max_pending_per_resource, status, completed_at, completed_by, allocation_saved_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8::text::round_status,$9,$10,$11) RETURNING id",
        )
        .bind(name)
        .bind("Hae vakiovuoroja valituille tiloille hakuaikana.")
        .bind(hel(open, 8, 0))
        .bind(hel(close, 16, 0))
        .bind(hel(from, 0, 0))
        .bind(hel(to, 0, 0))
        .bind(3)
        .bind(status)
        .bind(completed.then(|| hel(close + Duration::days(2), 10, 0)))
        .bind(completed.then_some(admin_id))
        .bind(completed.then(|| hel(close + Duration::days(1), 10, 0)))
        .fetch_one(&mut *tx)
        .await?;
        for &r in &round_res {
            sqlx::query(
                "INSERT INTO reservation_round_resources (round_id, resource_id) VALUES ($1,$2)",
            )
            .bind(id)
            .bind(resources[r].id)
            .execute(&mut *tx)
            .await?;
        }
        for g in org_groups {
            sqlx::query("INSERT INTO reservation_round_groups (round_id, group_id) VALUES ($1,$2)")
                .bind(id)
                .bind(g)
                .execute(&mut *tx)
                .await?;
        }
        round_ids.push(id);
    }
    summary.rounds = round_ids.len();
    // Normal bookings are not allowed on round resources once the active round's period starts.
    let round_block_from = hel(next_month, 0, 0);

    let org_users: Vec<usize> = users
        .iter()
        .enumerate()
        .filter(|(_, u)| org_groups.contains(&u.group_id))
        .map(|(i, _)| i)
        .collect();

    // Round applications. Each application is its own reservation with a single occurrence (one
    // slot) and a priority; applicants list 2-3 alternatives per resource, and different
    // applicants compete for the same slots from a shared pool. In the completed round the
    // allocation is already done: the first applicant to get a slot keeps it (confirmed), every
    // other application is cancelled. In the active round everything is still pending.
    let mut all: Vec<NewResv> = vec![];
    let applicants_per_round = if prod { 10 } else { 5 };
    for (round_no, from) in [(0usize, round_defs[0].3), (1usize, round_defs[1].3)] {
        let completed = round_no == 0;
        let mut taken = std::collections::HashSet::new();
        let mut granted = std::collections::HashSet::new();
        let mut applicants = std::collections::HashSet::new();
        while applicants.len() < applicants_per_round {
            let u = &users[*rng.pick(&org_users)];
            if !applicants.insert(u.id) {
                continue;
            }
            let r = *rng.pick(&round_res);
            // Shared slot pool: weekday evenings plus two lunch slots
            let pool: Vec<(i64, u32)> = vec![
                (0, 17),
                (1, 17),
                (2, 17),
                (3, 17),
                (4, 17),
                (1, 12),
                (3, 12),
            ];
            let mut picks: Vec<(i64, u32)> = vec![];
            let wanted = 2 + rng.below(2);
            while picks.len() < wanted {
                let s = *rng.pick(&pool);
                if !picks.contains(&s) {
                    picks.push(s);
                }
            }
            let title = format!("Vakiovuoro: {}", rng.pick(TITLES));
            let applied_at = hel(
                round_defs[round_no].1 + Duration::days(rng.range(0, 10)),
                12,
                0,
            );
            for (prio, (day, hour)) in picks.into_iter().enumerate() {
                let date = from + Duration::days(day);
                let (s, e) = (hel(date, hour, 0), hel(date, hour + 2, 0));
                let mut resv = NewResv::simple(u.id, title.clone(), "pending", applied_at);
                resv.round = Some((round_ids[round_no], prio as i32 + 1));
                resv.occurrences = vec![(resources[r].id, s, e)];
                if completed {
                    if taken.contains(&(r, day, hour)) || granted.contains(&(u.id, r)) {
                        resv.status = "cancelled";
                        resv.cancelled = Some((
                            hel(round_defs[0].3, 10, 0),
                            admin_id,
                            "Ei saanut vuoroa.".into(),
                        ));
                    } else {
                        taken.insert((r, day, hour));
                        granted.insert((u.id, r));
                        resv.status = "confirmed";
                    }
                } else if applicants.len() == 2 && prio == 2 {
                    // One alternative withdrawn by the applicant
                    resv.status = "cancelled";
                    resv.cancelled = Some((
                        applied_at + Duration::days(1),
                        u.id,
                        "Peruttu hakijan toimesta.".into(),
                    ));
                }
                all.push(resv);
            }
        }
    }

    // --- Regular reservations -------------------------------------------------------------
    let total = if prod { 260 } else { 45 };
    let mut busy: Vec<Vec<(Dt, Dt)>> = vec![vec![]; resources.len()];
    // Round allocations (confirmed) occupy their slots.
    for r in all.iter().filter(|r| r.status == "confirmed") {
        for (rid, s, e) in &r.occurrences {
            if let Some(i) = resources.iter().position(|x| x.id == *rid) {
                busy[i].push((*s, *e));
            }
        }
    }
    let range_start = month_start - Duration::days(21);
    let range_days = 31 + 21 + 45;
    let mut made = 0;
    let mut attempts = 0;
    while made < total && attempts < total * 40 {
        attempts += 1;
        // 65% of reservations land in the anchor month so the month view is dense.
        let day = if rng.chance(65) {
            month_start + Duration::days(rng.range(0, 30))
        } else {
            range_start + Duration::days(rng.range(0, range_days))
        };

        // Pick user and a resource they may use.
        let u = &users[rng.below(users.len())];
        let mut ri = rng.below(resources.len());
        if !specs[ri].public && !u.admin {
            ri = idx("Neuvotteluhuone A");
        }
        let res = &resources[ri];
        if !res.allowed_groups.is_empty() && !res.allowed_groups.contains(&u.group_id) {
            continue;
        }
        if res.blocks_only && day.weekday().number_from_monday() > 5 {
            continue;
        }
        let in_round_res = round_res.contains(&ri);

        // Duration and start time.
        let dur = {
            let pool = [60, 90, 120, 120, 180, 240];
            let mut m = res
                .default_minutes
                .filter(|_| rng.chance(40))
                .unwrap_or(*rng.pick(&pool));
            if let Some(lo) = res.min_minutes {
                m = m.max(lo)
            }
            if let Some(hi) = res.max_minutes {
                m = m.min(hi)
            }
            m
        };
        let multi_day = dur >= 1440;
        let (sh, sm) = if res.blocks_only {
            (8 + rng.range(0, 6) as u32, 0)
        } else {
            (
                8 + rng.range(0, 14) as u32,
                if rng.chance(50) { 0 } else { 30 },
            )
        };
        let start = hel(day, sh, sm);
        let mut end = start + Duration::minutes(dur);
        if res.blocks_only && end > hel(day, 18, 0) {
            end = hel(day, 18, 0);
            if end <= start {
                continue;
            }
        }
        if let Some(until) = res.reservable_until
            && end > until
        {
            continue;
        }
        if in_round_res && start >= round_block_from {
            continue;
        }
        if !multi_day && end > hel(day, 23, 59) {
            continue;
        }

        // Occurrences: single, weekly recurring, or two resources.
        let recurring = res.allow_recurring && !res.blocks_only && rng.chance(10);
        let (count, interval) = if recurring {
            (rng.range(3, 9), if rng.chance(30) { 2 } else { 1 })
        } else {
            (1, 1)
        };
        let mut occs: Vec<(usize, Dt, Dt)> = (0..count)
            .map(|k| {
                (
                    ri,
                    start + Duration::days(7 * interval * k),
                    end + Duration::days(7 * interval * k),
                )
            })
            .collect();
        if !recurring && !multi_day && rng.chance(10) {
            let others: Vec<usize> = (0..resources.len())
                .filter(|&i| {
                    i != ri
                        && resources[i].collection == res.collection
                        && resources[i].allowed_groups.is_empty()
                        && !resources[i].blocks_only
                })
                .collect();
            if !others.is_empty() {
                occs.push((*rng.pick(&others), start, end));
            }
        }
        if occs.iter().any(|(i, s, _)| {
            resources[*i].reservable_until.is_some_and(|u| *s > u)
                || (round_res.contains(i) && *s >= round_block_from)
        }) {
            continue;
        }

        // Status.
        let auto_confirmed = res.auto_confirm && rng.chance(80);
        let status: &'static str = if auto_confirmed {
            "confirmed"
        } else if start < now {
            if rng.chance(88) {
                "confirmed"
            } else {
                "cancelled"
            }
        } else {
            match rng.below(100) {
                0..=59 => "confirmed",
                60..=89 => "pending",
                _ => "cancelled",
            }
        };
        if status == "confirmed" && occs.iter().any(|(i, s, e)| overlaps(&busy[*i], *s, *e)) {
            continue;
        }

        let title = if made == 3 {
            LONG_TITLE.to_string()
        } else {
            rng.pick(TITLES).to_string()
        };
        let mut created_at = (start - Duration::days(rng.range(1, 40))).min(now);
        // Most requests are approved within a day, some take several. The request is made
        // early enough that the decision is already in the past.
        let decision_wait =
            (status == "confirmed" && !auto_confirmed && rng.chance(85)).then(|| {
                match rng.below(10) {
                    0..=5 => Duration::minutes(rng.range(20, 12 * 60)),
                    6..=8 => Duration::hours(rng.range(12, 48)),
                    _ => Duration::hours(rng.range(48, 120)),
                }
            });
        if let Some(wait) = decision_wait {
            created_at = created_at.min(now - wait);
        }
        let mut resv = NewResv::simple(u.id, title, status, created_at);
        resv.decided_at = decision_wait.map(|wait| created_at + wait);
        resv.occurrences = occs
            .iter()
            .map(|(i, s, e)| (resources[*i].id, *s, *e))
            .collect();
        if recurring {
            resv.rrule = Some(rrule_string(day, sh, sm, interval, count));
        }
        match rng.below(10) {
            0..=3 => resv.description_rich = Some(i18n_doc(rng.pick(DESCRIPTIONS))),
            4..=5 => resv.description = Some(rng.pick(DESCRIPTIONS).to_string()),
            _ => {}
        }
        resv.contact = u.contact.clone().filter(|_| rng.chance(70));
        if status == "pending" && rng.chance(25) {
            resv.message_to_admins =
                Some("Voisiko varauksen vahvistaa viikon sisällä? Kiitos!".into());
        }
        if status == "confirmed" {
            if rng.chance(25) {
                resv.admin_notes = Some("Avaimet noudettava toimistolta.".into());
            }
            resv.contract_id = res.contract.filter(|_| rng.chance(60));
        }
        if status == "cancelled" {
            let by = if rng.chance(50) { u.id } else { admin_id };
            let at = created_at + Duration::days(1);
            resv.cancelled = Some((at, by, rng.pick(CANCEL_REASONS).to_string()));
            // Cancelled while still waiting: withdrawn by the booker or rejected by staff
            resv.decided_at = Some(at.min(now));
        } else if status == "confirmed" {
            for (i, s, e) in &occs {
                busy[*i].push((*s, *e));
            }
        }
        all.push(resv);
        made += 1;
    }

    // Single dates edited or cancelled on their own (#38): the date leaves its series as a
    // reservation of its own and the series' rule excludes it
    let series: Vec<usize> = all
        .iter()
        .enumerate()
        .filter(|(_, r)| r.rrule.is_some() && r.status != "cancelled" && r.occurrences.len() >= 3)
        .map(|(i, _)| i)
        .take(2)
        .collect();
    for (n, &i) in series.iter().enumerate() {
        let mut date = detach_date(&mut all[i], 1);
        if n == 0 {
            // Moved an hour later, where that is free
            let moved: Vec<(Uuid, Dt, Dt)> = date
                .occurrences
                .iter()
                .map(|&(r, s, e)| (r, s + Duration::hours(1), e + Duration::hours(1)))
                .collect();
            let index_of = |r: Uuid| {
                resources
                    .iter()
                    .position(|x| x.id == r)
                    .expect("known resource")
            };
            let free = moved
                .iter()
                .all(|&(r, s, e)| !overlaps(&busy[index_of(r)], s, e));
            if free {
                for &(r, s, e) in &moved {
                    busy[index_of(r)].push((s, e));
                }
                date.occurrences = moved;
            }
            date.title = format!("{} (siirretty)", date.title);
        } else {
            let at = (date.occurrences[0].1 - Duration::days(2)).min(now);
            date.status = "cancelled";
            date.cancelled = Some((at, date.user_id, rng.pick(CANCEL_REASONS).to_string()));
            date.decided_at = Some(at);
        }
        all.push(date);
    }

    // A few days with many small reservations on one resource, to exercise month-view overflow.
    let busy_day = month_start + Duration::days(11);
    let ri = idx("Kabinetti");
    for k in 0..8 {
        let u = &users[(k * 3 + 2) % users.len()];
        let start = hel(busy_day, 8 + k as u32, 0);
        let end = start + Duration::minutes(45);
        if overlaps(&busy[ri], start, end) {
            continue;
        }
        busy[ri].push((start, end));
        let mut r = NewResv::simple(
            u.id,
            format!("Pikatapaaminen {}", k + 1),
            "confirmed",
            now - Duration::days(5),
        );
        r.occurrences = vec![(resources[ri].id, start, end)];
        all.push(r);
    }

    // Outlook-sourced, read-only reservations.
    for (n, name) in ["Kristallisali", "Neuvotteluhuone A"].iter().enumerate() {
        let ri = idx(name);
        for k in 0..3 {
            let day = month_start + Duration::days(2 + 9 * k + n as i64);
            let start = hel(day, 18, 0);
            let end = start + Duration::minutes(120);
            if overlaps(&busy[ri], start, end) {
                continue;
            }
            busy[ri].push((start, end));
            let mut r = NewResv::simple(
                admin_id,
                format!("Outlook: {} {}", name, k + 1),
                "confirmed",
                now - Duration::days(10),
            );
            r.source = "outlook";
            r.ical_uid = Some(format!("mock-outlook-{n}-{k}@{MOCK_DOMAIN}"));
            r.occurrences = vec![(resources[ri].id, start, end)];
            all.push(r);
        }
    }

    // --- Insert reservations --------------------------------------------------------------
    // Contracts of confirmed reservations up to a week ahead are mostly printed already, so
    // the schedule shows both printed and unprinted rows. Every third one stays unprinted.
    let print_until = now + Duration::days(7);
    for (i, r) in all.iter_mut().enumerate() {
        // Now and then the contact is someone else with an account (a board member booking
        // for the chair), so the person data search finds people on others' bookings
        if r.source == "kuutar" && i % 29 == 11 {
            let other = &users[4 + (i * 13) % (users.len() - 4)];
            if other.id != r.user_id && other.contact.is_some() {
                r.contact = other.contact.clone();
            }
        }
        let first_start = r.occurrences.iter().map(|o| o.1).min();
        let printed_at = match first_start {
            Some(start)
                if r.status == "confirmed"
                    && r.source == "kuutar"
                    && start < print_until
                    && i % 3 != 0 =>
            {
                Some((start - Duration::days(2)).min(now).max(r.created_at))
            }
            _ => None,
        };
        insert_reservation(&mut tx, r, printed_at).await?;
        summary.reservations += 1;
        summary.occurrences += r.occurrences.len();
    }

    // Outlook sync log samples.
    for (i, result) in ["imported", "updated", "cancelled", "ignored", "error"]
        .iter()
        .enumerate()
    {
        sqlx::query("INSERT INTO outlook_sync_log (graph_message_id, received_at, subject, result, detail) VALUES ($1,$2,$3,$4,$5)")
            .bind(format!("mock-msg-{i}"))
            .bind(now - Duration::hours(i as i64 * 7))
            .bind(format!("Meeting invite {i}"))
            .bind(result)
            .bind((*result == "error").then_some("Could not parse invite"))
            .execute(&mut *tx)
            .await?;
    }

    summary.news = seed_news(&mut tx, &mut rng, &users, now, org_groups[0], staff_group).await?;
    summary.bug_reports = seed_bug_reports(&mut tx, &users, now).await?;
    summary.survey_responses = seed_survey_responses(&mut tx, &mut rng, &users, now, prod).await?;
    summary.reservation_feedback =
        seed_reservation_feedback(&mut tx, &mut rng, &users, now, prod).await?;
    summary.reminders = seed_reminders(&mut tx, now).await?;
    summary.audit_events = seed_audit_events(&mut tx, &mut rng, &users, now, prod).await?;
    // Some members have turned optional emails off (never the dev login accounts)
    sqlx::query(
        r#"
        WITH ranked AS (
            SELECT id, row_number() OVER (ORDER BY email) AS n FROM users
            WHERE email LIKE $1 AND email NOT IN ($2, $3)
        )
        UPDATE users u
        SET email_reminders = ranked.n % 9 <> 1,
            email_feedback_requests = ranked.n % 5 <> 2,
            email_contact_copies = ranked.n % 11 <> 3
        FROM ranked WHERE ranked.id = u.id
        "#,
    )
    .bind(format!("%@{MOCK_DOMAIN}"))
    .bind(ADMIN_EMAIL)
    .bind(USER_EMAIL)
    .execute(&mut *tx)
    .await?;
    summary.email_log = seed_email_log(&mut tx, &mut rng, now).await?;

    // One account was removed (soft-deleted) a month ago; its bookings and answers remain,
    // as they do in production, for the person data search
    sqlx::query("UPDATE users SET deleted_at = $2 WHERE id = $1")
        .bind(users[users.len() - 1].id)
        .bind(now - Duration::days(30))
        .execute(&mut *tx)
        .await?;

    tx.commit().await.context("commit mock data")?;

    // One account was anonymized (GDPR erasure) the real way: someone with answered booking
    // feedback, so their past bookings and answers show under the placeholder name. Its
    // address is then put back under the mock domain, which `reset` and the synthetic-data
    // check go by; production gives `anonymized-<id>@anonymized.invalid`.
    let erased: Uuid = sqlx::query_scalar(
        "SELECT f.user_id FROM reservation_feedback f JOIN users u ON u.id = f.user_id \
         WHERE f.answered_at IS NOT NULL AND u.role = 'user' AND u.deleted_at IS NULL \
           AND u.email NOT IN ($1, $2) \
         ORDER BY f.start_time, u.email LIMIT 1",
    )
    .bind(ADMIN_EMAIL)
    .bind(USER_EMAIL)
    .fetch_one(pool)
    .await
    .context("pick the account to anonymize")?;
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(erased)
        .fetch_one(pool)
        .await?;
    crate::domains::privacy::anonymize::anonymize(pool, erased, users[0].id, &email, now)
        .await
        .map_err(|e| anyhow::anyhow!("anonymize mock account: {e:?}"))?;
    sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
        .bind(erased)
        .bind(format!("anonymized-{erased}@{MOCK_DOMAIN}"))
        .execute(pool)
        .await?;

    // A few bookings from two years back, past the retention period, then the retention rules
    // the server applies at startup: these end up anonymized under the shared placeholder
    // account. The run covers the whole database, as the server's does.
    let old_resources: Vec<Uuid> = sqlx::query_scalar(
        "SELECT r.id FROM resources r JOIN collections c ON c.id = r.collection_id \
         WHERE c.name = ANY($1) ORDER BY r.name LIMIT 3",
    )
    .bind(names(COLLECTIONS))
    .fetch_all(pool)
    .await?;
    let old_day = NaiveDate::from_ymd_opt(opts.anchor.year() - 2, 3, 10).expect("valid date");
    for (i, resource_id) in old_resources.iter().enumerate() {
        let user = &users[1 + i];
        let day = old_day + Duration::days(i as i64 * 40);
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO reservations (user_id, title, contact_person, contact_email, status, \
             created_at) VALUES ($1, $2, $3, $4, 'confirmed', $5) RETURNING id",
        )
        .bind(user.id)
        .bind(TITLES[i])
        .bind(user.contact.as_ref().map(|c| c.0.clone()))
        .bind(user.contact.as_ref().map(|c| c.1.clone()))
        .bind(hel(day, 9, 0) - Duration::days(14))
        .fetch_one(pool)
        .await?;
        sqlx::query(
            "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time, \
             created_at) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(resource_id)
        .bind(hel(day, 17, 0))
        .bind(hel(day, 20, 0))
        .bind(hel(day, 9, 0) - Duration::days(14))
        .execute(pool)
        .await?;
    }
    let mut conn = pool.acquire().await?;
    crate::domains::privacy::retention::run(&mut conn, now)
        .await
        .map_err(|e| anyhow::anyhow!("apply retention rules: {e:?}"))?;

    Ok(summary)
}

/// Sent emails of the last four months and what the mail service said about them: booking
/// emails to the booker (contacts copied in), reminders, feedback requests and sign-in codes.
/// Most arrive within seconds; the last few hours' are still pending, one address no longer
/// exists, and one domain (hidas.example.test) delivers slowly.
async fn seed_email_log(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut Rng,
    now: Dt,
) -> Result<usize> {
    const DEAD: &str = "vanha.osoite@example.test";
    const SLOW: [&str; 3] = [
        "sihteeri@hidas.example.test",
        "puheenjohtaja@hidas.example.test",
        "tilat@hidas.example.test",
    ];
    // (reservation, booker, booker email, contact email, status, first start, title)
    let bookings: Vec<(Uuid, Uuid, String, Option<String>, String, Dt, String)> = sqlx::query_as(
        r#"
        SELECT r.id, r.user_id, u.email, r.contact_email, r.status::text, min(o.start_time), r.title
        FROM reservations r
        JOIN users u ON u.id = r.user_id AND u.email LIKE $1
        JOIN occurrences o ON o.reservation_id = r.id
        WHERE r.source = 'kuutar'
        GROUP BY r.id, u.email
        HAVING min(o.start_time) > $2 - interval '110 days' AND min(o.start_time) < $2 + interval '30 days'
        ORDER BY min(o.start_time), r.id
        "#,
    )
    .bind(format!("%@{MOCK_DOMAIN}"))
    .bind(now)
    .fetch_all(&mut **tx)
    .await?;

    struct Row {
        kind: &'static str,
        recipient: String,
        role: &'static str,
        subject: String,
        user_id: Option<Uuid>,
        reservation_id: Option<Uuid>,
        sent_at: Dt,
    }
    let mut rows = Vec::new();
    for (i, (id, user_id, email, contact, status, start, title)) in bookings.iter().enumerate() {
        let created = (*start - Duration::days(rng.range(3, 25)))
            .min(now - Duration::hours(rng.range(1, 120)));
        let mut push = |kind: &'static str, subject: String, sent_at: Dt, rng: &mut Rng| {
            if sent_at > now {
                return;
            }
            rows.push(Row {
                kind,
                recipient: email.clone(),
                role: "to",
                subject: subject.clone(),
                user_id: Some(*user_id),
                reservation_id: Some(*id),
                sent_at,
            });
            // Contacts are copied in on booking emails; a few copies go to the dead address
            // or to the slow domain
            let copy = match contact.as_deref() {
                Some(c) if !c.eq_ignore_ascii_case(email) && kind.starts_with("reservation_") => {
                    Some(if i % 41 == 7 {
                        DEAD.to_string()
                    } else if i % 13 == 5 {
                        rng.pick(&SLOW).to_string()
                    } else {
                        c.to_lowercase()
                    })
                }
                _ => None,
            };
            if let Some(cc) = copy.filter(|_| {
                !matches!(
                    kind,
                    "reservation_reminder" | "reservation_feedback_request"
                )
            }) {
                rows.push(Row {
                    kind,
                    recipient: cc,
                    role: "cc",
                    subject,
                    user_id: Some(*user_id),
                    reservation_id: Some(*id),
                    sent_at,
                });
            }
        };
        push(
            "reservation_created",
            format!("Varaus vastaanotettu: {title}"),
            created,
            rng,
        );
        let decided = created + Duration::hours(rng.range(1, 40));
        match status.as_str() {
            "confirmed" => {
                push(
                    "reservation_confirmed",
                    format!("Varaus vahvistettu: {title}"),
                    decided,
                    rng,
                );
                push(
                    "reservation_reminder",
                    format!("Muistutus: {title}"),
                    *start - Duration::hours(14),
                    rng,
                );
                push(
                    "reservation_feedback_request",
                    format!("Miten varaus meni? {title}"),
                    *start + Duration::hours(20),
                    rng,
                );
            }
            "cancelled" => push(
                "reservation_cancelled",
                format!("Varaus peruttu: {title}"),
                decided,
                rng,
            ),
            _ => {}
        }
    }
    // Sign-in codes, a few a day
    let emails: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, email FROM users WHERE email LIKE $1 ORDER BY email")
            .bind(format!("%@{MOCK_DOMAIN}"))
            .fetch_all(&mut **tx)
            .await?;
    for day in 0..60 {
        for _ in 0..rng.range(1, 5) {
            let (user_id, email) = rng.pick(&emails).clone();
            rows.push(Row {
                kind: "sign_in_code",
                recipient: email,
                role: "to",
                subject: "Kirjautumiskoodisi - Varauskalenteri".to_string(),
                user_id: Some(user_id),
                reservation_id: None,
                sent_at: now - Duration::days(day) - Duration::minutes(rng.range(30, 600)),
            });
        }
    }

    // The dead address and the slow domain are always there, whatever the dataset's size, and
    // recent enough for the default 30 days
    for (n, (id, user_id, _, _, _, start, title)) in bookings.iter().rev().take(4).enumerate() {
        let recipient = if n == 0 { DEAD } else { SLOW[n - 1] };
        if rows.iter().filter(|r| r.recipient == recipient).count() >= 2 {
            continue;
        }
        rows.push(Row {
            kind: "reservation_created",
            recipient: recipient.to_string(),
            role: "cc",
            subject: format!("Varaus vastaanotettu: {title}"),
            user_id: Some(*user_id),
            reservation_id: Some(*id),
            sent_at: (*start - Duration::days(5)).min(now - Duration::days(1)),
        });
    }
    // One code just now, still waiting for its outcome
    if let Some((user_id, email)) = emails.first().cloned() {
        rows.push(Row {
            kind: "sign_in_code",
            recipient: email,
            role: "to",
            subject: "Kirjautumiskoodisi - Varauskalenteri".to_string(),
            user_id: Some(user_id),
            reservation_id: None,
            sent_at: now - Duration::minutes(20),
        });
    }

    let mut unknown_seen = false;
    for (i, row) in rows.iter().enumerate() {
        let age = now - row.sent_at;
        let (status, delivered_at, details): (&str, Option<Dt>, Option<&str>) =
            if row.recipient == DEAD {
                (
                    "failed",
                    None,
                    Some("553 5.3.0 <vanha.osoite@example.test>... No such user"),
                )
            } else if age < Duration::hours(6) {
                ("accepted", None, None)
            } else if row.recipient.ends_with("@hidas.example.test") {
                let delay = Duration::minutes(rng.range(18, 240));
                ("delivered", Some(row.sent_at + delay), Some("250 2.0.0 Ok"))
            } else if age > Duration::days(14) && (i % 60 == 30 || !unknown_seen) {
                // The mail service no longer knew it when asked
                unknown_seen = true;
                ("unknown", None, None)
            } else {
                let delay = if rng.chance(5) {
                    Duration::seconds(rng.range(120, 540))
                } else {
                    Duration::seconds(rng.range(1, 25))
                };
                ("delivered", Some(row.sent_at + delay), Some("250 2.0.0 Ok"))
            };
        sqlx::query(
            r#"
            INSERT INTO email_log
                (kind, recipient, role, subject, user_id, reservation_id, sent_at, status,
                 delivered_at, details, checked_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                    CASE WHEN $8 = 'accepted' THEN NULL ELSE $11::timestamptz END)
            "#,
        )
        .bind(row.kind)
        .bind(&row.recipient)
        .bind(row.role)
        .bind(&row.subject)
        .bind(row.user_id)
        .bind(row.reservation_id)
        .bind(row.sent_at)
        .bind(status)
        .bind(delivered_at)
        .bind(details)
        .bind(now - Duration::hours(3))
        .execute(&mut **tx)
        .await?;
    }
    // Blocked addresses: the dead contact address, and one member's own address, which the
    // member is asked to fix at their next visit (never the login accounts used in dev)
    let member: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, email FROM users WHERE email LIKE $1 AND email NOT IN ($2, $3) \
         AND role = 'user' ORDER BY email LIMIT 1",
    )
    .bind(format!("%@{MOCK_DOMAIN}"))
    .bind(ADMIN_EMAIL)
    .bind(USER_EMAIL)
    .fetch_optional(&mut **tx)
    .await?;
    let mut blocked = vec![(DEAD.to_string(), now - Duration::days(9), 3)];
    if let Some((user_id, email)) = member {
        let sent_at = now - Duration::days(4);
        sqlx::query(
            r#"
            INSERT INTO email_log
                (kind, recipient, role, subject, user_id, sent_at, status, details, checked_at)
            VALUES ('reservation_reminder', $1, 'to', 'Muistutus: varauksesi huomenna', $2, $3,
                    'failed', '550 5.1.1 The email account that you tried to reach does not exist',
                    $4)
            "#,
        )
        .bind(&email)
        .bind(user_id)
        .bind(sent_at)
        .bind(now - Duration::hours(3))
        .execute(&mut **tx)
        .await?;
        blocked.push((email, sent_at + Duration::hours(20), 1));
    }
    for (email, blocked_at, skipped) in blocked {
        sqlx::query(
            r#"
            INSERT INTO email_blocks (email, reason, details, blocked_at, skipped, last_skipped_at)
            VALUES ($1, 'mailbox_not_found',
                    (SELECT details FROM email_log WHERE recipient = $1 AND status = 'failed'
                     ORDER BY sent_at DESC LIMIT 1),
                    $2, $3, $4)
            ON CONFLICT (email) DO NOTHING
            "#,
        )
        .bind(&email)
        .bind(blocked_at)
        .bind(skipped)
        .bind(now - Duration::days(1))
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query("UPDATE email_sync_state SET synced_at = $1, last_error = NULL")
        .bind(now - Duration::hours(3))
        .execute(&mut **tx)
        .await?;
    Ok(rows.len())
}

/// Audit log (#32) of the last four months: sign-ins (some failed), profile and booking
/// changes, admins reading people's details and one impersonation. Addresses are from the
/// documentation range 192.0.2.0/24, which `reset` uses to find them.
async fn seed_audit_events(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut Rng,
    users: &[UserRec],
    now: Dt,
    prod: bool,
) -> Result<usize> {
    const AGENTS: [&str; 3] = [
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
        "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
    ];
    let user_ids: Vec<Uuid> = users.iter().map(|u| u.id).collect();
    let admins: Vec<Uuid> = users.iter().filter(|u| u.admin).map(|u| u.id).collect();
    let bookings: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, user_id FROM reservations WHERE user_id = ANY($1) ORDER BY created_at, id",
    )
    .bind(&user_ids)
    .fetch_all(&mut **tx)
    .await?;

    struct Ev {
        at: Dt,
        actor: Option<Uuid>,
        impersonator: Option<Uuid>,
        method: &'static str,
        route: &'static str,
        target: Option<(&'static str, String)>,
        status: i16,
        fields: &'static [&'static str],
    }
    let total = if prod { 400 } else { 60 };
    let mut events = vec![];
    for i in 0..total {
        let at = now - Duration::minutes(rng.range(5, 120 * 24 * 60));
        let user = *rng.pick(&user_ids);
        let admin = *rng.pick(&admins);
        let booking = (!bookings.is_empty()).then(|| *rng.pick(&bookings));
        let ev = match rng.below(100) {
            0..=34 => Ev {
                at,
                actor: Some(user),
                impersonator: None,
                method: "POST",
                route: "/auth/login",
                target: None,
                status: 200,
                fields: &["email", "password"],
            },
            35..=39 => Ev {
                at,
                actor: None,
                impersonator: None,
                method: "POST",
                route: "/auth/login",
                target: Some(("users", user.to_string())),
                status: 401,
                fields: &["email", "password"],
            },
            40..=49 => Ev {
                at,
                actor: Some(user),
                impersonator: None,
                method: "PATCH",
                route: "/users/me",
                target: None,
                status: 200,
                fields: &[
                    "default_contact_email",
                    "default_contact_person",
                    "default_contact_phone",
                    "email",
                    "language",
                    "name",
                ],
            },
            50..=64 => match booking {
                Some((id, owner)) => Ev {
                    at,
                    actor: Some(owner),
                    impersonator: None,
                    method: "POST",
                    route: "/reservations",
                    target: Some(("reservations", id.to_string())),
                    status: 201,
                    fields: &[
                        "contact_email",
                        "contact_person",
                        "contact_phone",
                        "occurrences",
                        "title",
                    ],
                },
                None => continue,
            },
            65..=72 => match booking {
                Some((id, _)) => Ev {
                    at,
                    actor: Some(admin),
                    impersonator: None,
                    method: "PATCH",
                    route: "/reservations/{id}",
                    target: Some(("reservations", id.to_string())),
                    status: 200,
                    fields: &["status"],
                },
                None => continue,
            },
            73..=77 => match booking {
                Some((id, owner)) => Ev {
                    at,
                    actor: Some(owner),
                    impersonator: None,
                    method: "POST",
                    route: "/reservations/{id}/cancel",
                    target: Some(("reservations", id.to_string())),
                    status: 200,
                    fields: &["reason"],
                },
                None => continue,
            },
            78..=89 => Ev {
                at,
                actor: Some(admin),
                impersonator: None,
                method: "GET",
                route: "/users/{id}",
                target: Some(("users", user.to_string())),
                status: 200,
                fields: &[],
            },
            90..=95 => Ev {
                at,
                actor: Some(admin),
                impersonator: None,
                method: "GET",
                route: "/people/{id}",
                target: Some(("people", user.to_string())),
                status: 200,
                fields: &[],
            },
            _ => Ev {
                at,
                actor: Some(admin),
                impersonator: None,
                method: "PATCH",
                route: "/users/{id}",
                target: Some(("users", user.to_string())),
                status: 200,
                fields: &["group_ids"],
            },
        };
        events.push((i, ev));
    }
    // One admin helped a user by acting as them for a moment
    if let (Some(&admin), Some(user)) = (admins.first(), users.get(5)) {
        let at = now - Duration::days(9) - Duration::hours(3);
        events.push((
            total,
            Ev {
                at,
                actor: Some(admin),
                impersonator: None,
                method: "POST",
                route: "/auth/impersonate/{user_id}",
                target: Some(("users", user.id.to_string())),
                status: 200,
                fields: &[],
            },
        ));
        events.push((
            total + 1,
            Ev {
                at: at + Duration::minutes(4),
                actor: Some(user.id),
                impersonator: Some(admin),
                method: "PATCH",
                route: "/users/me",
                target: None,
                status: 200,
                fields: &["default_contact_phone"],
            },
        ));
    }

    for (i, ev) in &events {
        sqlx::query(
            "INSERT INTO audit_events (at, actor_id, impersonator_id, method, route, target_type, \
             target_id, status, ip, user_agent, fields) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(ev.at)
        .bind(ev.actor)
        .bind(ev.impersonator)
        .bind(ev.method)
        .bind(ev.route)
        .bind(ev.target.as_ref().map(|t| t.0))
        .bind(ev.target.as_ref().map(|t| t.1.clone()))
        .bind(ev.status)
        .bind(format!("192.0.2.{}", 10 + i % 200))
        .bind(AGENTS[i % AGENTS.len()])
        .bind(ev.fields.iter().map(|f| f.to_string()).collect::<Vec<_>>())
        .execute(&mut **tx)
        .await?;
    }
    Ok(events.len())
}

/// Reminders already sent for the bookings of the last three days, as the scheduler would have
/// sent them
async fn seed_reminders(tx: &mut Transaction<'_, Postgres>, now: Dt) -> Result<usize> {
    // Occurrences were made just now; date them to their reservation, as if booked back then
    // (the scheduler reminds only bookings made before the morning's reminders)
    sqlx::query(
        "UPDATE occurrences o SET created_at = r.created_at \
         FROM reservations r JOIN users u ON u.id = r.user_id \
         WHERE r.id = o.reservation_id AND u.email LIKE $1 AND o.created_at > r.created_at",
    )
    .bind(format!("%@{MOCK_DOMAIN}"))
    .execute(&mut **tx)
    .await?;

    // Sent at 09:00 Helsinki time the day before each booking
    let result = sqlx::query(
        "INSERT INTO reservation_reminders (reservation_id, start_time, user_id, sent_at) \
         SELECT reservation_id, start_time, user_id, sent_at FROM ( \
             SELECT o.reservation_id, o.start_time, r.user_id, \
                    ((o.start_time AT TIME ZONE 'Europe/Helsinki')::date - 1 + time '09:00') \
                        AT TIME ZONE 'Europe/Helsinki' AS sent_at, \
                    min(o.created_at) AS booked_at \
             FROM occurrences o \
             JOIN reservations r ON r.id = o.reservation_id \
             JOIN resources res ON res.id = o.resource_id \
             WHERE r.status = 'confirmed' AND r.source = 'kuutar' AND r.deleted_at IS NULL \
               AND o.start_time < $1 AND o.start_time >= $1 - interval '3 days' \
               AND res.reminders <> 'off' \
             GROUP BY o.reservation_id, o.start_time, r.user_id \
         ) b \
         WHERE booked_at < sent_at \
         ON CONFLICT DO NOTHING",
    )
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(result.rows_affected() as usize)
}

/// Bug reports: guests and users, with and without a reply address, open and handled, some
/// with recent client errors in their context. Every context carries `"seed": "mock"` so
/// `reset` finds the guest reports.
async fn seed_bug_reports(
    tx: &mut Transaction<'_, Postgres>,
    users: &[UserRec],
    now: Dt,
) -> Result<usize> {
    const REPORTS: &[(&str, &str)] = &[
        (
            "Varauslomake ei tallennu, nappi vain pyörii.",
            "/reservations/create",
        ),
        (
            "Kalenteri näyttää väärän viikon kun vaihdan kuukautta.",
            "/calendar",
        ),
        ("En saa kirjautumiskoodia sähköpostiin.", "/"),
        ("Sopimuksen tulostus tuottaa tyhjän sivun.", "/contracts"),
        (
            "Toistuvan varauksen yksi kerta katosi listasta.",
            "/reservations",
        ),
        (
            "The English page still shows some Finnish words.",
            "/resources",
        ),
        ("Mobiilissa valikko jää auki sivun vaihtuessa.", "/news"),
        ("Tilastosivu latautuu todella hitaasti.", "/stats"),
        (
            "Kun peruin varauksen, sain virheilmoituksen mutta se silti peruuntui.",
            "/reservations",
        ),
        ("Hakukenttä ei löydä tilaa sen lyhenteellä.", "/resources"),
        ("Saunan varaus näkyy kahteen kertaan.", "/calendar"),
        ("Kuva ei näy resurssin tiedoissa.", "/resources"),
    ];
    let admin = users.iter().find(|u| u.admin).map(|u| u.id);
    for (i, (message, page)) in REPORTS.iter().enumerate() {
        // Every third one is from a guest; the dev user sent the first
        let user = match i {
            0 => Some(&users[1]),
            _ if i % 3 == 2 => None,
            _ => users.get(4 + i * 7),
        };
        let wants_reply = i % 2 == 0;
        let reply_email = wants_reply.then(|| match user {
            Some(_) => format!("reply{i}@{MOCK_DOMAIN}"),
            None => format!("guest{i}@{MOCK_DOMAIN}"),
        });
        let errors = if i % 4 == 0 {
            serde_json::json!([
                { "kind": "api", "method": "POST", "path": "/reservations", "status": 500,
                  "at": (now - Duration::days(i as i64) - Duration::minutes(2)).to_rfc3339() }
            ])
        } else {
            serde_json::json!([])
        };
        let context = serde_json::json!({
            "seed": "mock",
            "href": page,
            "title": "Kuutar",
            "locale": if i == 5 { "en" } else { "fi" },
            "theme": if i % 5 == 0 { "dark" } else { "light" },
            "viewport": if i == 6 { "390x844" } else { "1440x900" },
            "online": true,
            "clientVersion": "0.9.0",
            "serverVersion": "0.9.0",
            "recentErrors": errors,
        });
        let created_at = now - Duration::days(i as i64 * 3) - Duration::hours(i as i64);
        let handled = i >= 7;
        sqlx::query(
            "INSERT INTO bug_reports (user_id, message, wants_reply, reply_email, context, \
             user_agent, created_at, handled_at, handled_by, admin_notes) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(user.map(|u| u.id))
        .bind(*message)
        .bind(wants_reply)
        .bind(reply_email)
        .bind(context)
        .bind(if i == 6 {
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 Version/18.1 Mobile/15E148 Safari/604.1"
        } else {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/142.0 Safari/537.36"
        })
        .bind(created_at)
        .bind(handled.then(|| created_at + Duration::days(1)))
        .bind(handled.then_some(admin).flatten())
        .bind((i == 7).then_some("Korjattu versiossa 0.9.0."))
        .execute(&mut **tx)
        .await?;
    }
    Ok(REPORTS.len())
}

/// Satisfaction survey answers over the last six months, mostly good, some with written
/// feedback, a few read by an admin, plus dismissals. The dev user (`users[1]`) has none, so
/// the survey can be tried by setting a percentage.
async fn seed_survey_responses(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut Rng,
    users: &[UserRec],
    now: Dt,
    prod: bool,
) -> Result<usize> {
    const FEEDBACK: &[&str] = &[
        "Selkeä ja nopea käyttää.",
        "Varaaminen onnistui puhelimella helposti.",
        "Kalenterinäkymä on hyvä, mutta tilojen kuvat puuttuvat.",
        "Hyväksyntä kesti pari päivää, muuten toimi.",
        "Easy to use, thanks!",
        "Hakutoiminto voisi löytää tilat myös lyhenteillä.",
    ];
    const SUGGESTIONS: &[&str] = &[
        "Mahdollisuus kopioida edellinen varaus.",
        "Muistutus sähköpostiin päivää ennen varausta.",
        "Kalenterin tilaus omaan puhelimeen (iCal).",
        "Tilan avainten noutotiedot varausvahvistukseen.",
    ];
    let total = if prod { 60 } else { 12 };
    let admin = users.iter().find(|u| u.admin).map(|u| u.id);
    let mut count = 0;
    for i in 0..total {
        // Skip the dev accounts so they can still be asked
        let user = &users[4 + (i * 3) % (users.len() - 4)];
        let created_at =
            now - Duration::days(rng.range(1, 180)) - Duration::minutes(rng.range(0, 600));
        if i % 7 == 6 {
            sqlx::query(
                "INSERT INTO survey_responses (user_id, outcome, created_at) VALUES ($1, 'dismissed', $2)",
            )
            .bind(user.id)
            .bind(created_at)
            .execute(&mut **tx)
            .await?;
        } else {
            // Mostly 4–5, some 3, a few low ones
            let rating: i16 = match rng.below(10) {
                0 => 2,
                1 | 2 => 3,
                3..=6 => 4,
                _ => 5,
            };
            let feedback = rng.chance(45).then(|| *rng.pick(FEEDBACK));
            let suggestions = rng.chance(30).then(|| *rng.pick(SUGGESTIONS));
            let read = (feedback.is_some() || suggestions.is_some())
                && created_at < now - Duration::days(30);
            sqlx::query(
                "INSERT INTO survey_responses (user_id, outcome, rating, feedback, suggestions, \
                 created_at, handled_at, handled_by) VALUES ($1, 'answered', $2, $3, $4, $5, $6, $7)",
            )
            .bind(user.id)
            .bind(rating)
            .bind(feedback)
            .bind(suggestions)
            .bind(created_at)
            .bind(read.then(|| created_at + Duration::days(2)))
            .bind(read.then_some(admin).flatten())
            .execute(&mut **tx)
            .await?;
        }
        count += 1;
    }
    Ok(count)
}

/// Post-reservation feedback for bookings that ended in the last two months: answers (some
/// reporting problems or damage, some handled), dismissals and open requests. The dev user
/// (`users[1]`) gets a history of their own: two recent bookings left open, so the front-page
/// cards show once reservation feedback is switched on, older answered and skipped ones, some
/// from before feedback was asked, and two upcoming bookings.
async fn seed_reservation_feedback(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut Rng,
    users: &[UserRec],
    now: Dt,
    prod: bool,
) -> Result<usize> {
    const ISSUES: &[&str] = &[
        "Projektori ei löytänyt kannettavaa HDMI:n kautta.",
        "Tila oli edellisen käyttäjän jäljiltä siivoamatta.",
        "Ovikoodi ei toiminut, pääsimme sisään vasta talonmiehen avulla.",
        "Astianpesukone ei käynnistynyt.",
        "The speakers kept cutting out.",
    ];
    const DAMAGE: &[&str] = &[
        "Yksi tuoli hajosi, jalka irtosi.",
        "Lasi rikkoutui keittiössä.",
        "Valkotaulun tussit loppuivat ja yksi tussi kuivui.",
    ];
    const COMMENTS: &[&str] = &[
        "Kaikki toimi hyvin, kiitos!",
        "Tila oli juuri sopivan kokoinen.",
        "Lisää tuoleja olisi tarvittu.",
        "Great space for our meetup.",
    ];

    // The dev user's own history, on resources that are free at those times: two recent
    // bookings left open (the home-page cards), older ones answered or skipped, some from
    // before feedback was asked, and a couple ahead (one waiting for approval)
    #[derive(Clone, Copy, PartialEq)]
    enum Dev {
        Open,
        Answered,
        AnsweredWithProblem,
        Dismissed,
        NotAsked,
        Upcoming,
        Pending,
    }
    let dev = &users[1];
    let plan: [(i64, &str, i64, Dev); 9] = [
        (1, "Hallituksen kokous", 2, Dev::Open),
        (3, "Lautapeli-ilta", 1, Dev::Open),
        (9, "Opintopiiri", 1, Dev::Answered),
        (16, "Saunailta", 1, Dev::AnsweredWithProblem),
        (23, "Kerhon kokous", 1, Dev::Dismissed),
        (75, "Syyskauden avajaiset", 2, Dev::NotAsked),
        (110, "Vuosikokous", 1, Dev::NotAsked),
        (-4, "Leffailta", 1, Dev::Upcoming),
        (-12, "Joulupuurot", 1, Dev::Pending),
    ];
    let mut count = 0;
    for (days_ago, title, resource_count, kind) in plan {
        let day = (now - Duration::days(days_ago))
            .with_timezone(&Helsinki)
            .date_naive();
        let start = Helsinki
            .from_local_datetime(&day.and_hms_opt(17, 0, 0).unwrap())
            .unwrap()
            .with_timezone(&Utc);
        let end = start + Duration::hours(3);
        let resources: Vec<Uuid> = sqlx::query_scalar(
            "SELECT r.id FROM resources r WHERE r.deleted_at IS NULL \
             AND NOT EXISTS (SELECT 1 FROM occurrences o WHERE o.resource_id = r.id \
                             AND o.start_time < $2 AND o.end_time > $1) \
             ORDER BY r.name LIMIT $3",
        )
        .bind(start)
        .bind(end)
        .bind(resource_count)
        .fetch_all(&mut **tx)
        .await?;
        if resources.is_empty() {
            continue;
        }
        let status = if kind == Dev::Pending {
            "pending"
        } else {
            "confirmed"
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO reservations (user_id, title, status, created_at) \
             VALUES ($1, $2, $3::reservation_status, $4) RETURNING id",
        )
        .bind(dev.id)
        .bind(title)
        .bind(status)
        .bind((start - Duration::days(10)).min(now))
        .fetch_one(&mut **tx)
        .await?;
        for resource in &resources {
            sqlx::query(
                "INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) \
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(resource)
            .bind(start)
            .bind(end)
            .execute(&mut **tx)
            .await?;
        }
        if matches!(kind, Dev::NotAsked | Dev::Upcoming | Dev::Pending) {
            continue;
        }
        let answered = matches!(kind, Dev::Answered | Dev::AnsweredWithProblem);
        let problem = kind == Dev::AnsweredWithProblem;
        sqlx::query(
            "INSERT INTO reservation_feedback (reservation_id, start_time, end_time, user_id, \
             created_at, emailed_at, answered_at, dismissed_at, rating, attendee_count, \
             had_issues, issue_description, had_damage, comments) \
             VALUES ($1, $2, $3, $4, $3, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(id)
        .bind(start)
        .bind(end)
        .bind(dev.id)
        .bind((days_ago > 1).then(|| end + Duration::hours(14)))
        .bind(answered.then(|| end + Duration::hours(16)))
        .bind((kind == Dev::Dismissed).then(|| end + Duration::hours(16)))
        .bind(answered.then_some(if problem { 3_i16 } else { 5 }))
        .bind(answered.then_some(if problem { 6 } else { 14 }))
        .bind(answered.then_some(problem))
        .bind(problem.then_some("Saunan kiuas ei lämmennyt kunnolla."))
        .bind(answered.then_some(false))
        .bind((kind == Dev::Answered).then_some("Kaikki sujui hyvin, kiitos!"))
        .execute(&mut **tx)
        .await?;
        count += 1;
    }

    // Everyone else's recent bookings
    let limit: i64 = if prod { 45 } else { 10 };
    let bookings: Vec<(Uuid, Dt, Dt, Uuid, Vec<Uuid>)> = sqlx::query_as(
        "SELECT o.reservation_id, o.start_time, max(o.end_time), r.user_id, \
                array_agg(o.resource_id ORDER BY o.resource_id) \
         FROM occurrences o JOIN reservations r ON r.id = o.reservation_id \
         WHERE r.status = 'confirmed' AND r.source = 'kuutar' AND r.deleted_at IS NULL \
           AND r.user_id <> $2 AND o.start_time > $1 - interval '60 days' AND o.start_time < $1 \
           AND NOT EXISTS (SELECT 1 FROM reservation_feedback f \
                           WHERE f.reservation_id = o.reservation_id AND f.start_time = o.start_time) \
         GROUP BY o.reservation_id, o.start_time, r.user_id \
         HAVING max(o.end_time) <= $1 \
         ORDER BY max(o.end_time) DESC, o.reservation_id \
         LIMIT $3",
    )
    .bind(now)
    .bind(dev.id)
    .bind(limit)
    .fetch_all(&mut **tx)
    .await?;
    let admin = users.iter().find(|u| u.admin).map(|u| u.id);
    for (i, (reservation_id, start, end, user_id, resources)) in bookings.iter().enumerate() {
        let recent = *end > now - Duration::days(14);
        let emailed_at = (*end < now - Duration::days(1)).then(|| *end + Duration::hours(14));
        let (answered_at, dismissed_at) = match (i % 10, recent) {
            (0, true) => (None, None),
            (1, _) => (None, Some(*end + Duration::hours(15))),
            _ => (Some(*end + Duration::hours(rng.range(14, 60))), None),
        };
        let answered_at = answered_at.map(|at| at.min(now));
        let dismissed_at = dismissed_at.map(|at| at.min(now));
        let had_issues = answered_at.map(|_| rng.chance(20));
        let had_damage = answered_at.map(|_| rng.chance(8));
        let rating: Option<i16> = answered_at.map(|_| match (had_issues, had_damage) {
            (_, Some(true)) => 2,
            (Some(true), _) => 3,
            _ => [4, 4, 5, 5, 5, 3][rng.below(6)],
        });
        // Older answers are mostly handled; the newest are left for the badge
        let handled = answered_at.is_some_and(|at| at < now - Duration::days(2)) && i % 3 != 2;
        sqlx::query(
            "INSERT INTO reservation_feedback (reservation_id, start_time, end_time, user_id, \
             created_at, emailed_at, answered_at, dismissed_at, rating, attendee_count, \
             had_issues, issue_description, issue_resource_ids, had_damage, damage_description, \
             comments, handled_at, handled_by, admin_notes) \
             VALUES ($1,$2,$3,$4,$3,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
        )
        .bind(reservation_id)
        .bind(start)
        .bind(end)
        .bind(user_id)
        .bind(emailed_at)
        .bind(answered_at)
        .bind(dismissed_at)
        .bind(rating)
        .bind(answered_at.map(|_| rng.range(3, 60) as i32))
        .bind(had_issues)
        .bind((had_issues == Some(true)).then(|| *rng.pick(ISSUES)))
        .bind(if had_issues == Some(true) && resources.len() > 1 {
            vec![resources[0]]
        } else {
            vec![]
        })
        .bind(had_damage)
        .bind((had_damage == Some(true)).then(|| *rng.pick(DAMAGE)))
        .bind(answered_at.and_then(|_| rng.chance(30).then(|| *rng.pick(COMMENTS))))
        .bind(handled.then(|| answered_at.unwrap() + Duration::days(2)))
        .bind(handled.then_some(admin).flatten())
        .bind((handled && had_damage == Some(true)).then_some("Korvattu, laskutettu varaajalta."))
        .execute(&mut **tx)
        .await?;
        count += 1;
    }
    Ok(count)
}

/// News items: every visibility level, a draft, a scheduled item, current and expired highlights,
/// and read rows. `user@example.test` (in `member_group`) is left with a few unread items.
async fn seed_news(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut Rng,
    users: &[UserRec],
    now: Dt,
    member_group: Uuid,
    staff_group: Uuid,
) -> Result<usize> {
    struct Item {
        visibility: &'static str,
        groups: Vec<Uuid>,
        /// Days before `now`; None = draft, negative = scheduled
        published_days_ago: Option<i64>,
        /// None = not highlighted; Some(None) = highlighted until removed
        highlight_until_days: Option<Option<i64>>,
        rich_body: bool,
    }
    let item = |visibility, published_days_ago, highlight_until_days| Item {
        visibility,
        groups: vec![],
        published_days_ago,
        highlight_until_days,
        rich_body: false,
    };
    let items = [
        Item {
            rich_body: true,
            ..item("public", Some(1), Some(Some(40)))
        },
        Item {
            rich_body: true,
            ..item("users", Some(3), Some(None))
        },
        item("public", Some(20), Some(Some(-2))),
        item("users", Some(6), None),
        Item {
            groups: vec![member_group],
            ..item("groups", Some(4), None)
        },
        Item {
            groups: vec![staff_group],
            ..item("groups", Some(8), None)
        },
        item("public", Some(30), None),
        Item {
            rich_body: true,
            ..item("public", Some(45), None)
        },
        item("users", Some(60), None),
        item("public", Some(90), None),
        item("users", None, None),
        item("users", Some(-5), Some(Some(30))),
    ];
    let author = users[0].id;
    let mut ids = vec![];
    for ((fi, sv, en), it) in NEWS.iter().zip(items.iter()) {
        let title = json!({"fi": fi, "sv": sv, "en": en});
        let blurb = json!({
            "fi": format!("{fi}: lyhyt kuvaus, joka näkyy listassa ja etusivulla."),
            "sv": format!("{sv}: en kort beskrivning som visas i listan och på startsidan."),
            "en": format!("{en}: a short summary shown in the list and on the home page."),
        });
        let body_doc = |heading: &str, text: &str, items: [&str; 2]| {
            if it.rich_body {
                let item = |t: &str| json!({"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]});
                json!({"type": "doc", "content": [
                    {"type": "paragraph", "content": [{"type": "text", "text": text}]},
                    {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": heading}]},
                    {"type": "bulletList", "content": [item(items[0]), item(items[1])]},
                ]})
            } else {
                doc(text)
            }
        };
        let body = json!({
            "fi": body_doc(
                "Muistettavaa",
                "Esimerkkitiedote. Tähän kirjoitetaan tiedotteen koko teksti.",
                ["Tarkista vapaat ajat kalenterista.", "Kysy lisää ylläpidolta."],
            ),
            "sv": body_doc(
                "Att komma ihåg",
                "Exempelmeddelande. Här skrivs hela texten.",
                ["Kolla lediga tider i kalendern.", "Fråga administratörerna om mer."],
            ),
            "en": body_doc(
                "Good to know",
                "Example news item. The full text goes here.",
                ["Check free times in the calendar.", "Ask the admins for more."],
            ),
        });
        let published_at = it.published_days_ago.map(|d| now - Duration::days(d));
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO news (title, blurb, body, visibility, published_at, highlighted, highlight_until, created_by, created_at) \
             VALUES ($1, $2, $3, $4::text::news_visibility, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(title)
        .bind(blurb)
        .bind(body)
        .bind(it.visibility)
        .bind(published_at)
        .bind(it.highlight_until_days.is_some())
        .bind(it.highlight_until_days.flatten().map(|d| now + Duration::days(d)))
        .bind(author)
        .bind(published_at.unwrap_or(now) - Duration::hours(2))
        .fetch_one(&mut **tx)
        .await?;
        for group_id in &it.groups {
            sqlx::query("INSERT INTO news_visibility_groups (news_id, group_id) VALUES ($1, $2)")
                .bind(id)
                .bind(group_id)
                .execute(&mut **tx)
                .await?;
        }
        ids.push((id, it.published_days_ago));
    }

    // Older items (a week or more) are read by some users; admin and user@example.test have
    // read all of them, so their newest items stay unread.
    for (index, user) in users.iter().enumerate() {
        for (id, days_ago) in &ids {
            let Some(days_ago) = *days_ago else { continue };
            let old = days_ago >= 7;
            let read = if index < 2 {
                old
            } else {
                old && rng.chance(40)
            };
            if read {
                sqlx::query("INSERT INTO news_reads (user_id, news_id, read_at) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
                    .bind(user.id)
                    .bind(id)
                    .bind(now - Duration::days(days_ago - 1))
                    .execute(&mut **tx)
                    .await?;
            }
        }
    }

    Ok(ids.len())
}

/// Takes the `index`th time of a series (every resource booked at it) into a reservation of its
/// own, as splitting it off in the app would, and excludes that time from the series' rule.
fn detach_date(series: &mut NewResv, index: usize) -> NewResv {
    let mut starts: Vec<Dt> = series.occurrences.iter().map(|o| o.1).collect();
    starts.sort();
    starts.dedup();
    let start = starts[index];
    let (taken, kept): (Vec<_>, Vec<_>) = series
        .occurrences
        .iter()
        .copied()
        .partition(|o| o.1 == start);
    series.occurrences = kept;
    if let Some(rule) = &mut series.rrule {
        rule.push_str(&format!(
            "\nEXDATE;TZID=Europe/Helsinki:{}",
            start.with_timezone(&Helsinki).format("%Y%m%dT%H%M%S")
        ));
    }
    NewResv {
        user_id: series.user_id,
        title: series.title.clone(),
        description: series.description.clone(),
        description_rich: series.description_rich.clone(),
        rrule: None,
        status: series.status,
        admin_notes: series.admin_notes.clone(),
        message_to_admins: series.message_to_admins.clone(),
        contact: series.contact.clone(),
        contract_id: series.contract_id,
        cancelled: series.cancelled.clone(),
        source: series.source,
        ical_uid: None,
        round: series.round,
        created_at: series.created_at,
        decided_at: series.decided_at,
        occurrences: taken,
    }
}

fn base_clone<'a, T: Clone>(t: &'a T) -> T {
    t.clone()
}

async fn insert_reservation(
    tx: &mut Transaction<'_, Postgres>,
    r: &NewResv,
    contract_printed_at: Option<Dt>,
) -> Result<()> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, title, description, description_rich, rrule, status, admin_notes, \
         message_to_admins, contact_person, contact_email, contact_phone, contract_id, cancelled_at, cancelled_by, \
         cancel_reason, source, ical_uid, ical_sequence, round_id, round_priority, created_at, contract_printed_at) \
         VALUES ($1,$2,$3,$4,$5,$6::text::reservation_status,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22) \
         RETURNING id",
    )
    .bind(r.user_id)
    .bind(&r.title)
    .bind(&r.description)
    .bind(&r.description_rich)
    .bind(&r.rrule)
    .bind(r.status)
    .bind(&r.admin_notes)
    .bind(&r.message_to_admins)
    .bind(r.contact.as_ref().map(|c| c.0.clone()))
    .bind(r.contact.as_ref().map(|c| c.1.clone()))
    .bind(r.contact.as_ref().map(|c| c.2.clone()))
    .bind(r.contract_id)
    .bind(r.cancelled.as_ref().map(|c| c.0))
    .bind(r.cancelled.as_ref().map(|c| c.1))
    .bind(r.cancelled.as_ref().map(|c| c.2.clone()))
    .bind(r.source)
    .bind(&r.ical_uid)
    .bind(r.ical_uid.as_ref().map(|_| 0i32))
    .bind(r.round.map(|x| x.0))
    .bind(r.round.map(|x| x.1))
    .bind(r.created_at)
    .bind(contract_printed_at)
    .fetch_one(&mut **tx)
    .await?;
    // The trigger recorded the final status at creation; a decided request waited first
    if let Some(decided_at) = r.decided_at {
        sqlx::query(
            "UPDATE reservation_status_events SET to_status = 'pending' WHERE reservation_id = $1",
        )
        .bind(id)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO reservation_status_events (reservation_id, from_status, to_status, changed_at) \
             VALUES ($1, 'pending', $2::text::reservation_status, $3)",
        )
        .bind(id)
        .bind(r.status)
        .bind(decided_at)
        .execute(&mut **tx)
        .await?;
    }
    for (res, s, e) in &r.occurrences {
        sqlx::query("INSERT INTO occurrences (reservation_id, resource_id, start_time, end_time) VALUES ($1,$2,$3,$4)")
            .bind(id)
            .bind(res)
            .bind(s)
            .bind(e)
            .execute(&mut **tx)
            .await?;
    }
    if let Some((round, _)) = r.round
        && r.status == "confirmed"
    {
        sqlx::query(
            "INSERT INTO reservation_round_allocations (round_id, reservation_id) VALUES ($1,$2)",
        )
        .bind(round)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
