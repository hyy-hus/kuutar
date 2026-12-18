import { faker } from "@faker-js/faker/locale/fi";
import type { components } from "#/api/schema";

/**
 * Deterministic, fictional API objects for stories and tests. Nothing here is derived from
 * production data. Call `resetFixtures()` to restart the sequence.
 */
type Resource = components["schemas"]["Resource"];
type Reservation = components["schemas"]["Reservation"];
type News = components["schemas"]["News"];
type Round = components["schemas"]["Round"];
type FeedbackStats = components["schemas"]["FeedbackStats"];
type Me = components["schemas"]["MeResponse"];
type AuditEvent = components["schemas"]["AuditEvent"];
type AuditPerson = components["schemas"]["AuditPerson"];
type DeliverySummary = components["schemas"]["DeliverySummary"];
type DeliveryCounts = components["schemas"]["DeliveryCounts"];
type FailedEmail = components["schemas"]["FailedEmail"];
type BlockedAddress = components["schemas"]["BlockedAddress"];

const NOW = "2026-11-11T09:00:00.000Z";

export function resetFixtures(seed = 7) {
	faker.seed(seed);
}
resetFixtures();

export function makeResource(overrides: Partial<Resource> = {}): Resource {
	return {
		id: faker.string.uuid(),
		collection_id: faker.string.uuid(),
		name: `${faker.word.adjective()} ${faker.word.noun()}`,
		allow_recurring: true,
		auto_confirm: false,
		auto_confirm_group_ids: [],
		blocks_only: false,
		booking_window: { type: "default" },
		booking_window_state: {},
		reminders: "default",
		can_reserve: true,
		is_public: true,
		reservation_restricted: false,
		reservable_group_ids: [],
		visible_group_ids: [],
		created_at: NOW,
		updated_at: NOW,
		...overrides,
	};
}

export function makeReservation(
	overrides: Partial<Reservation> = {},
): Reservation {
	return {
		id: faker.string.uuid(),
		user_id: faker.string.uuid(),
		user_name: faker.person.fullName(),
		user_email: `${faker.string.alphanumeric(8).toLowerCase()}@example.test`,
		title: faker.helpers.arrayElement([
			"Hallituksen kokous",
			"Sitsit",
			"Elokuvailta",
			"Workshop",
		]),
		status: "confirmed",
		source: "kuutar",
		created_at: NOW,
		updated_at: NOW,
		...overrides,
	};
}

/** The signed-in user (`/users/me`): a fictional member with default contact details */
/**
 * An address for a fake person. Names can have letters like ä or é, which an email field
 * rejects, so they are spelled in plain ASCII.
 */
export function mockEmail(first: string, last: string) {
	return `${first}.${last}@example.test`
		.normalize("NFD")
		.replace(/[^A-Za-z0-9.@-]/g, "")
		.toLowerCase();
}

export function makeMe(overrides: Partial<Me> = {}): Me {
	const first = faker.person.firstName();
	const last = faker.person.lastName();
	const email = mockEmail(first, last);
	return {
		id: faker.string.uuid(),
		name: `${first} ${last}`,
		email,
		role: "user",
		language: "fi",
		group_ids: [],
		default_contact_person: `${first} ${last}`,
		default_contact_email: email,
		default_contact_phone: "+358 40 555 0101",
		profile_reviewed_at: NOW,
		profile_review_due: false,
		email_problem: null,
		email_reminders: true,
		email_feedback_requests: true,
		email_contact_copies: true,
		last_seen_at: NOW,
		moderated_resource_ids: [],
		impersonator: null,
		created_at: NOW,
		updated_at: NOW,
		...overrides,
	};
}

/** A published news item; `NewsSummary` fields are a subset, so it works for lists too */
export function makeNews(overrides: Partial<News> = {}): News {
	const title = faker.helpers.arrayElement([
		"Joulun aukioloajat",
		"Kevään varauskierros avautuu",
		"Grillin käyttöohjeet",
	]);
	return {
		id: faker.string.uuid(),
		title: { fi: title, en: `${title} (en)` },
		blurb: { fi: `${title}: lyhyt kuvaus.` },
		body: null,
		visibility: "public",
		visible_group_ids: [],
		published_at: "2026-11-10T09:00:00.000Z",
		highlighted: false,
		highlight_until: null,
		is_read: false,
		created_at: NOW,
		updated_at: NOW,
		...overrides,
	};
}

/** A reservation round whose application window is open at the fixtures' NOW */
export function makeRound(overrides: Partial<Round> = {}): Round {
	return {
		id: faker.string.uuid(),
		name: faker.helpers.arrayElement([
			"Kevään varauskierros",
			"Salin ennakkovarauskierros",
		]),
		description: null,
		applications_open_at: "2026-11-09T22:00:00.000Z",
		applications_close_at: "2026-11-15T21:59:00.000Z",
		period_start: "2027-01-10T22:00:00.000Z",
		period_end: "2027-06-21T20:59:00.000Z",
		max_pending_per_resource: 3,
		resource_ids: [faker.string.uuid()],
		group_ids: [faker.string.uuid()],
		status: "active",
		phase: "open",
		completed_at: null,
		created_at: NOW,
		...overrides,
	};
}

/** Feedback figures for the admin stats section; trend covers four weeks */
export function makeFeedbackStats(
	overrides: Partial<FeedbackStats> = {},
): FeedbackStats {
	return {
		survey_enabled: true,
		booking_feedback_enabled: true,
		bug_reports: {
			received: 3,
			from_guests: 1,
			wants_reply: 1,
			handled: 2,
			median_handling_hours: 5,
			open_now: 2,
		},
		survey: {
			answered: 12,
			dismissed: 4,
			average_rating: 4.25,
			distribution: [0, 1, 1, 4, 6],
			with_text: 5,
			unread_now: 3,
		},
		bookings: {
			requested: 40,
			answered: 18,
			dismissed: 6,
			average_rating: 3.9,
			distribution: [1, 1, 3, 6, 7],
			with_issues: 3,
			with_damage: 1,
			attendees_total: 210,
			average_attendees: 11.7,
			unhandled_now: 4,
			resources: [
				{
					resource_id: "res-club",
					resource_name: "Kerhohuone",
					answers: 11,
					average_rating: 4.3,
					issues: 1,
					damage: 0,
				},
				{
					resource_id: "res-sauna",
					resource_name: "Sauna",
					answers: 7,
					average_rating: 3.1,
					issues: 2,
					damage: 1,
				},
			],
		},
		trend: [
			["2026-11-02", 1, 3, 4.3, 5, 4.2],
			["2026-11-09", 0, 4, 4.0, 4, 3.5],
			["2026-11-16", 2, 0, null, 6, 3.8],
			["2026-11-23", 0, 5, 4.4, 3, 4.0],
		].map(([start, bugs, sa, savg, ba, bavg]) => ({
			start: start as string,
			bug_reports: bugs as number,
			survey_answers: sa as number,
			survey_average: savg as number | null,
			booking_answers: ba as number,
			booking_average: bavg as number | null,
		})),
		...overrides,
	};
}

/** A fictional account as the audit log shows it */
export function makeAuditPerson(
	overrides: Partial<AuditPerson> = {},
): AuditPerson {
	const first = faker.person.firstName();
	const last = faker.person.lastName();
	return {
		id: faker.string.uuid(),
		name: `${first} ${last}`,
		email: mockEmail(first, last),
		...overrides,
	};
}

let auditId = 1000;

/** An audit log event: by default a member editing their own details */
export function makeAuditEvent(
	overrides: Partial<AuditEvent> = {},
): AuditEvent {
	auditId += 1;
	return {
		id: auditId,
		at: NOW,
		actor: makeAuditPerson(),
		impersonator: null,
		method: "PATCH",
		route: "/users/me",
		target_type: "users",
		target_id: null,
		target_label: null,
		status: 200,
		ip: "192.0.2.10",
		user_agent:
			"Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
		fields: ["default_contact_phone", "name"],
		...overrides,
	};
}

/** Delivery figures: mostly delivered within seconds */
export function makeDeliveryCounts(
	overrides: Partial<DeliveryCounts> = {},
): DeliveryCounts {
	return {
		sent: 120,
		delivered: 112,
		failed: 2,
		pending: 5,
		unknown: 1,
		slow: 3,
		median_seconds: 9,
		...overrides,
	};
}

/** An email that could not be delivered: the mailbox does not exist */
export function makeFailedEmail(
	overrides: Partial<FailedEmail> = {},
): FailedEmail {
	const person = makeAuditPerson();
	return {
		id: faker.string.uuid(),
		sent_at: NOW,
		kind: "reservation_confirmed",
		recipient: "vanha.osoite@example.test",
		role: "cc",
		subject: "Varaus vahvistettu: Hallituksen kokous",
		details: "553 5.3.0 <vanha.osoite@example.test>... No such user",
		user_id: person.id,
		user_name: person.name,
		reservation_id: faker.string.uuid(),
		...overrides,
	};
}

/** The email delivery page's data for the last 30 days */
export function makeDeliverySummary(
	overrides: Partial<DeliverySummary> = {},
): DeliverySummary {
	return {
		status_enabled: true,
		synced_at: NOW,
		sync_error: null,
		days: 30,
		totals: makeDeliveryCounts(),
		by_kind: [
			{
				kind: "sign_in_code",
				...makeDeliveryCounts({
					sent: 64,
					delivered: 63,
					failed: 0,
					pending: 1,
					unknown: 0,
					slow: 2,
					median_seconds: 6,
				}),
			},
			{
				kind: "reservation_confirmed",
				...makeDeliveryCounts({
					sent: 30,
					delivered: 27,
					failed: 2,
					pending: 1,
					unknown: 0,
					slow: 1,
					median_seconds: 11,
				}),
			},
			{
				kind: "reservation_reminder",
				...makeDeliveryCounts({
					sent: 26,
					delivered: 22,
					failed: 0,
					pending: 3,
					unknown: 1,
					slow: 0,
					median_seconds: 8,
				}),
			},
		],
		problem_domains: [
			{
				domain: "vanha.example.test",
				...makeDeliveryCounts({
					sent: 2,
					delivered: 0,
					failed: 2,
					pending: 0,
					unknown: 0,
					slow: 0,
					median_seconds: null,
				}),
			},
			{
				domain: "hidas.example.test",
				...makeDeliveryCounts({
					sent: 8,
					delivered: 8,
					failed: 0,
					pending: 0,
					unknown: 0,
					slow: 6,
					median_seconds: 1390,
				}),
			},
		],
		failures: [makeFailedEmail()],
		...overrides,
	};
}

export function makeBlockedAddress(
	overrides: Partial<BlockedAddress> = {},
): BlockedAddress {
	return {
		email: "vanha.osoite@example.test",
		reason: "mailbox_not_found",
		details: "553 5.3.0 <vanha.osoite@example.test>... No such user",
		blocked_at: NOW,
		skipped: 3,
		last_skipped_at: NOW,
		user_id: null,
		user_name: null,
		contact_reservations: 2,
		...overrides,
	};
}
