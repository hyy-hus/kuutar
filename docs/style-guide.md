# Kuutar UI style guide

How Kuutar's client looks and how pages are put together. Read this before UI work and keep it in
step with the code: when you add a reusable pattern, add it here. The source of truth is the code
(`client/src/styles.css` and the components in `client/src/components/`); this file explains how to
use them. Reference screenshots live in [`screenshots/pages/`](screenshots/pages/) and are
regenerated with `pnpm screenshots` (see `CLAUDE.md`).

## Character

Quiet, dense and functional. Warm stone greys, black primary buttons, thin borders and no drop
shadows. Colour is reserved for state (status chips, callouts) and for the purple accent on links and
focus. The app is used by students and staff to get a booking done, so pages lead with the task and
avoid decoration.

![Home page](screenshots/pages/home.png)

## Colour tokens

Defined in `client/src/styles.css` as CSS variables, redefined under `.dark`, and exposed to
Tailwind through `@theme inline`. Prefer the token classes in new code; they switch with the theme on
their own.

| Token class | Use |
|---|---|
| `bg-surface` | Page background |
| `bg-surface-raised` | Cards, list rows, panels |
| `bg-surface-muted` | Recessed areas (toolbars, inline panels) |
| `bg-surface-hover` | Hover tint (used by `hover-card`) |
| `border-line-subtle` | Default 1px borders on cards, sections and inputs |
| `border-line-strong` | Emphasised borders, hover outline, the shell divider |
| `text-ink` / `text-ink-muted` | Body text / secondary text (meta lines, subtitles, counts) |
| `text-accent`, `outline-accent-focus` | Links, the accent dot, the focus ring (purple) |
| `*-status-{neutral,success,warning,danger,info}-{bg,line,ink}` | State colours; use them only through `StatusChip` and `Callout` |

Much existing code still spells out `text-stone-900 dark:text-stone-100` and
`text-stone-600 dark:text-stone-400`. These match `text-ink` and `text-ink-muted`. Both forms are
fine; don't mix them within one element.

Other rules:
- The stone palette is overridden in dark mode (`--color-stone-700…950`) to be warmer. Don't hardcode hex values.
- Rich-text links are amber (`richTextClassName` in `client/src/utils/richText.ts`); UI links are the accent purple.
- Status is never shown by colour alone: always pair it with text and, where the state has one, an icon.

## Typography

| Element | Classes |
|---|---|
| Page title (h1, in `PageHeader`) | `text-2xl font-bold tracking-tight` |
| Section title (h2) | `text-lg font-semibold` |
| Card title | `text-base font-bold` (`EntityCard`) or `text-sm font-bold` in compact list rows |
| Body | `text-sm` |
| Meta, captions, hints | `text-xs text-ink-muted`; times and counts get `tabular-nums` |
| Sidebar group label | `text-xs font-mono uppercase tracking-wider text-ink-muted` |
| Hero (guest home only) | `text-4xl font-extrabold tracking-tight` |

## Shape, spacing, interaction

- **Radius:** `rounded-md` for controls, cards and sections; `rounded-sm` for chips.
- **Borders:** 1px `border-line-subtle`. Use a dashed border only for empty states (`EmptyState`) and the danger zone.
- **Shadows:** none. Hover on a clickable card or row is `hover-card`, which draws a thicker inset border plus a surface tint, so nothing shifts.
- **Focus:** add `focus-ring` to every interactive element that isn't a `Button` (which already has it).
- **Rhythm:** `PageContainer` stacks children with vertical spacing. Inside a section use `space-y-3`; between grid columns use `gap-6`.
- **Icons:** `lucide-react`, 16px in nav and rows, 18px in buttons, 12–14px in chips and back links. Decorative icons get `aria-hidden`.
- **Loading:** a `Loader2` with `animate-spin` (18px) and a muted text line, centred in the section (`p-8`).

## Page anatomy

Every page is a `PageContainer` with a `PageHeader` at the top.

| Width | Use |
|---|---|
| `wide` (`max-w-7xl`) | Lists, grids, tables, dashboards |
| `default` (`max-w-3xl`) | Detail pages |
| `narrow` (`max-w-xl`) | Single-column forms |
| `FormLayout` (`max-w-5xl`) | Create/edit pages |
| No cap (`w-full`) | The calendar only: its grid uses the whole screen. Its toolbar holds the resource filter as a button with a popover (`ResourceFilter`, labelled Suodata with the selection summary, e.g. "Kaikki resurssit (17)") so no extra row is needed above the grid. For signed-in users the same menu starts with a Varaaja section (`PersonFilter`, passed as the filter's `extra`): a name search, or the chosen person with "Näytä kaikkien varaukset". The button then shows the name before the resource summary (`extraSummary`). The person is kept in `?user=` only, not remembered between visits. It has three views: Päivä (day columns), Resurssi (one day, a lane per selected resource in filter order, shown even when empty; the lane header links to the resource, and a lane the user can't book at a free time is striped and has no booking cells) and Kuukausi. Both hour views draw on `TimeGrid`. Display settings sit behind one Näkymä button (`CalendarDisplayMenu`, a popover with a labelled `SegmentedControl` per setting, both remembered in `localStorage`): Tuntirivin korkeus, and in the days view Ryhmittele päällekkäiset varaukset (Resurssi / Varaaja / Aika), which decides how overlapping events sit side by side: each overlap cluster shares the day column's width, with one key's events in adjacent columns (`layoutDay` + `eventGrouping` in `utils/calendarUtils.ts`) |

`PageHeader` slots:
- `title`: the nav label on list pages, the entity name on detail pages. No icon.
- `subtitle`: one muted line, e.g. a count ("Yhteensä 6 kokoelmaa").
- `actions`: at most one primary button, then secondary (`outline`) ones.
- `back`: a `BackLink` ("Takaisin …"), shown above the title.
- `status`: a `StatusChip` next to the title on detail pages.

There is no divider under the header.

### List pages

A `PageHeader` with a count subtitle and a primary "Lisää …" action, then a grid of `EntityCard`s
(`grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3`) or a stacked list. When there is nothing to show, use `EmptyState`.

When one list has views that differ in kind rather than in a filter (Omat varaukset: Tulevat /
Menneet), switch them with a `SegmentedControl role="tablist"` under the header, kept in a `tab`
search param so the view can be linked. Its `dot` marks a view that needs the user (past bookings
waiting for feedback).

![Collections list](screenshots/pages/collections.png)

`EntityCard` rules:
- The whole card is the link. Never put edit or delete buttons, or ids, on a card.
- Optional leading icon.
- One meta line.
- The description is clamped to two lines. Omit it when empty; never print a placeholder.
- At most 3 badges, and only for non-default states.

Compact list rows (home page sections) use
`focus-ring block rounded-md hover-card border border-line-subtle bg-surface-raised p-3`: a bold
`text-sm` title, then a `text-xs` muted line, with a `StatusChip` on the right when there is one.

### Section header with "see all"

```tsx
<div className="flex items-center justify-between gap-2">
  <h2 className="text-lg font-semibold">…</h2>
  <Button variant="ghost" size="sm" asChild>
    <Link to="…"><span>Selaa kaikkia</span><ChevronRight size={14} /></Link>
  </Button>
</div>
```

### Detail pages

Use `DetailLayout`. The header holds the back link, the title, a status chip and actions (the
primary action, then "Muokkaa" as `outline`). The body is made of L2 sections (bordered
`rounded-md` boxes or `Callout`s). Destructive actions go only in `dangerZone`, as `danger-outline`
buttons inside the dashed red "Vaaralliset toiminnot" section. The collapsed "Tekniset tiedot" footer
shows the id and timestamps.

![Resource detail](screenshots/pages/resource-detail.png)

### Forms

Short forms use `FormLayout` with a `PageHeader` (back link + "Muokkaa …" or "Uusi …"), the fields,
then `FormActions`. Long forms use `GuidedFormLayout`: numbered `FormSection`s with a sticky index
and summary on wide screens, and `StickyFormActions`.

![Collection edit](screenshots/pages/collection-edit.png)

- **Labels:** `text-sm font-medium` above the field. Mark required fields with `*` (`aria-hidden`) and give the input `aria-required`.
- **Errors:** `text-xs text-red-600 dark:text-red-400` under the field; pass `isError` to `Input`.
- **Localized fields:** `LocalizedRichTextEditor` (rich text) and `LocalizedTextField` (plain text, single line or `multiline`) put FI/SV/EN `LocaleTabs` above the field. A dot marks the languages that have content. Require one language, not all three; readers fall back fi → en → sv (`getLocalizedDoc`, `getLocalizedString`).
- **Actions:** `FormActions` puts the primary button first ("Tallenna muutokset" / "Luo …", with an icon) and a ghost "Peruuta" after it. Never put the primary button on the right.

## Components to reach for

| Need | Component |
|---|---|
| Buttons | `Button`: `default` (black, primary), `outline` (secondary), `secondary`, `ghost` (toolbar, "see all", cancel), `danger-outline` (unconfirmed destructive), `danger` (only the confirm button inside a confirmation dialog). Sizes `sm`/`md`/`lg`/`icon`/`iconSm`. Use `asChild` to render a `Link` |
| State label | `StatusChip`: warning = pending, success = confirmed/open, danger = cancelled/rejected, neutral = past/inactive, info = informational |
| Neutral tag | `Chip` (names, categories). Toggleable: `ToggleChip`; multi-select: `ChipSelect` |
| Notice | `Callout` (`info`/`warning`/`danger`/`success`, optional title and action). It replaces every ad-hoc coloured box |
| Nothing to show | `EmptyState` (icon, title, optional text and action) |
| Choose one of a few | `SegmentedControl` |
| Pick groups | `GroupChecklist` |
| Date / time | `DateInput`, `DateTimeInput` |
| Rich text | `LocalizedRichTextEditor` to edit, `RichTextContent` to render (with locale fallback) |
| Localized plain text | `LocalizedTextField` to edit, `getLocalizedString` to read |
| Announcement on the home page | `HighlightedNews`: card with a 4px accent left edge (`border-l-4 border-l-accent`), small meta line, bold title, muted text and a ghost "Lue lisää" link; optional dismiss ✕ |
| Reservation round the user can take part in | `RoundNotice`: an info `Callout` per round that says, for its phase, what to do (open: "Hae varausjaksoa" + "Avaa kierros"; upcoming: dates only). Shown on the home page and in Omat varaukset |
| Tooltip | `Tooltip` (the collapsed sidebar uses it for labels) |
| Reservations in an admin list | `ReservationTable` (`AdminReservationTable.tsx`): rows with the reservation, resource, time and actions (approve/reject, print), stacked as cards below the `@4xl` container width. `groupByDay` adds sticky day headers; a printed contract shows a neutral "Tulostettu" `StatusChip`. Used by Hyväksynnät (the pending queue) and Aikataulu (the week or month, one row per occurrence). Wrap it in an `@container` |
| Booking window | `BookingWindowFields`: a `SegmentedControl` (Oletus for resources, Ei rajaa, Liukuva, Jaksoittain, Päivämäärään asti), the numbers for the chosen type and a muted sentence describing the rule. `WindowSummary` turns a saved window's state from the API into "Nyt voi varata … asti. Helmikuu avautuu …". Used on Yleiset asetukset and in the resource form |
| Pick moderators | `ModeratorFields`: two searchable `GroupChecklist`s, ordinary users and groups, plus a muted line with the moderators inherited from the collection. In the resource and collection forms |
| Availability right now | `AvailabilityChip` ("Vapaa nyt" success, "Varattu klo X asti" neutral, "Rajoitus klo X asti" warning; nothing for resources the user can't book) on resource cards and the resource page. `FreeNowList` on the home page lists only the free ones (at most 8) with a "Varaa nyt" button that fills the booking form, and counts the rest. Both read `useResourceAvailability`, which computes `utils/resourceAvailability.ts` from today's data |
| A person | The person page (`/people/$id`, from the search bar's Henkilöt group) is a `DetailLayout` with the name, "Näytä kalenterissa" (the calendar filtered to them, from their next booking) and their upcoming bookings as `ReservationCard`s. Only names leave the API: no emails or contact details, and only people with bookings the user can see in the calendar can be found |
| Period of a list | `PeriodNavigator` in a `FilterBar`: arrows, a start date and a length. Lengths default to 1/3/6/12 months; pass `lengths={["week", 1]}` for a week or a month |
| Figures and charts (Tilastot) | `components/stats/`: `StatCard` (mono eyebrow + big number + muted hint) in a row of four, `Panel` around each chart or list, `BarList` for rankings and distributions (collapses past 8 rows behind "Näytä kaikki"), `BusyHoursHeatmap` (weekday × 24 h, purple steps, toggle to booked hours only). The page filters with `PeriodNavigator` + `ResourceFilter` in one `FilterBar`, like the calendar |
| One time of a recurring item | `OccurrenceList` with a `renderAction` per row, shown on hover on pointer devices. Reservations use `OccurrenceActions` (ghost "Muokkaa tätä aikaa" link to the edit form with `?occurrence=`, and "Peru tämä aika", which opens `CancelReservationDialog` with its own title and text); both split the time off the series in the same request. Restrictions and blocks use `DetachOccurrenceButton`. Offer them only where `canSplitOccurrence` holds |
| Small form in a dialog | radix `Dialog` styled like `CancelReservationDialog`: title, a one-line description, fields, inline `role="alert"` error, right-aligned buttons (ghost "Peruuta", then the primary). On success, swap the form for an `<output>` thank-you and a "Sulje" button; there are no toasts. `BugReportDialog` is one, opened from anywhere with `openBugReportDialog()` |
| Feedback items (admin) | `FeedbackStatusChip` (Avoin warning / Käsitelty success) on list rows and detail headers, and `HandledControls` at the end of the detail page: "Merkitse käsitellyksi" / "Avaa uudelleen" plus admin notes. Lists filter Avoimet / Käsitellyt / Kaikki with a `SegmentedControl` |
| Rating 1–5 | `RatingInput`: five numbered radio boxes in a row with "Huono" and "Erinomainen" under the ends. The question is its accessible name (`label`) |
| Feedback admin pages | `FeedbackTabs` under the `PageHeader` of every page in Ylläpito → Palaute, with each tab's open count. Moderators only have the booking feedback page, so the tabs are hidden for them |
| Booking feedback answer | `BookingFeedbackAnswer`: rating chip, "Jotain rikki" (danger) and "Ongelmia" (warning) chips, attendees, then the texts; on the staff list and the reservation page |
| Event log rows (Tapahtumaloki) | `AuditEventList`: one row per event in the bordered list style, with the time, who ("X käyttäjänä Y" when impersonating), a readable action from `utils/auditAction.ts`, the target linked to its page, and a danger `StatusChip` only for failures. Each row is a `<details>` that opens to the request, the field names sent, the IP and the browser. The page filters in a `FilterBar` (person, target, dates, a "Vain epäonnistuneet" `ToggleChip`), keeps them in search params, and pages with Edellinen / Seuraava |
| Person data (Henkilötiedot, GDPR) | `/admin/privacy`: a labelled search field (kept in `?q=`, follows typing after a pause), then "Käyttäjätilit" as compact list rows (deleted accounts get a neutral "Poistettu …" chip) and "Maininnat muualla" as a bordered list: source · field, a `MatchSnippet` (the text around the match, the match in an amber `<mark>`, `utils/matchSnippet.ts`) and links to the record and its account. `/admin/privacy/$id` is a `DetailLayout` with "Lataa JSON" as the primary action and one section per kind of data; per-booking details open in a `<details>`. Each mention has a ghost "Tyhjennä" (`confirm()` first). Anonymizing is in the report's danger zone (below) |
| Email delivery (Sähköpostit) | The page reuses the Tilastot pieces: four `StatCard`s (sent, delivered %, failed, over 10 min) and `Panel`s around `DeliveryTable` (counts per email kind or recipient domain, a plain `<table>` that scrolls sideways; nonzero failures and slow counts are bold, never coloured). Failed emails are an `EmailFailureList` in the bordered list style. Blocked addresses are a `BlockedAddressList` in the same bordered list style, with a small outline "Poista esto" button per row. One email's outcome is an `EmailStatusChip` (Perillä success, Epäonnistui danger, Odottaa / Ei tiedossa neutral) |
| Irreversible action (type to confirm) | `AnonymizeDialog` is the pattern for actions that can't be undone and touch a person's data: a radix `Dialog` that lists in plain words what will happen, a field labelled "Kirjoita vahvistukseksi …" that must match (case-insensitive) before the `danger` button works, and on success an `<output>` summary of what was done with a "Sulje" button. Reversible deletions keep using `confirm()` |
| Admin acting as a user | `ImpersonationBanner`: a full-width warning-tinted strip above the header (icon, "Toimit käyttäjänä …", "Palaa omaan istuntoon"). The only use of the status tokens outside `StatusChip` and `Callout`, because it describes the whole session, not page content. Don't add other global banners next to it |

Before writing a new component, check `client/src/components/` and the Storybook stories. A new
reusable component gets a `*.stories.tsx` and, if it has logic, a `*.test.tsx`.

## Shell and navigation

The sidebar (`SideBar.tsx`) has two groups, "Varaaminen" and "Ylläpito", each with a mono uppercase
label. Items are `text-sm font-medium` with a 16px icon. The active item is inverted
(`bg-stone-800 text-stone-100`, light in dark mode). When collapsed, the sidebar becomes an icon rail
with tooltips. Each nav item has an access level (`public` / `auth` / `staff` / `admin`). `staff` is admins and moderators (users who decide some resources' reservations): only Hyväksynnät and Aikataulu use it. Pages a moderator can open check `requireStaffGuard`, every other admin page `requireAdminGuard`, and rows they may not decide stay read-only (`ReservationTable`'s `canDecide`). A 2px dark border
(`border-stone-800 dark:border-stone-600`) separates the header and sidebar from the content.

A nav item can carry a `badge` count, e.g. unread news: an accent pill on the right
(`bg-accent text-surface rounded-full`, capped at `99+`) when expanded, an accent dot on the icon
when collapsed. The count always goes into the link's accessible name ("Tiedotteet, 3 lukematonta"),
since the pill is `aria-hidden`; give `badgeText` when the count is not "unread" (Palaute: "2 avointa"). Badge counts are cached queries without polling; refresh them by
invalidating after the action that changes them.

### Asking for feedback

"Ilmoita ongelmasta" is in the account menu (guests: the settings menu) and the footer, never a
floating button. Prompts that ask users something (surveys, post-reservation questions) are
dismissible cards in the page body, on the home page only (plus the page an email link opens);
never a global banner, modal or popup. `SurveyCard` is the pattern: the question and a
`RatingInput` first, the optional text fields only after a rating is picked, an × "Ei nyt,
kiitos" that counts as an answer for the cooldown, and an `<output>` thank-you in place of the
form. `BookingFeedbackCard` follows it for bookings: the booking's time and resources under the
question, and follow-up questions as yes/no pairs that reveal their text field only on "Kyllä".
On the home page several cards stack, at most three before a "Näytä N muuta" button. Past
bookings (`PastBookingRow`) show the same state for good: "Odottaa palautetta" with an "Anna
palaute" button that opens the card inline, the rating chip and "Näytä vastauksesi" once answered,
and nothing when no feedback was asked.

### Blocking prompts

Only something the user must do before using the app may block it, and the one such prompt is
the yearly profile check (`ProfileReview`, #35). It takes the place of the routed page inside the
shell (`_app.tsx` renders it instead of `<Outlet />`), so the header, sidebar and URL stay; once
it is done, the page the user opened appears without a redirect. It is a normal form page
(`FormLayout`, `PageHeader`, `FormSection`s) whose primary action finishes the task and whose
secondary action is "Kirjaudu ulos", never a dismiss. It is never shown to an admin acting as the
user. The profile fields themselves are `ProfileForm`, shared with Omat tiedot.

### Secret links

A link that works without signing in, such as the calendar feed (`CalendarFeedSection` on Omat
tiedot), is a read-only `Input` in monospace (selects all on focus) with an outline "Kopioi linkki"
button that turns into "Kopioitu" for two seconds. Below it, one muted line says who can see what
through the link and not to share it. Replacing the link is a ghost "Luo uusi linkki" button with a
`confirm()` saying the old link stops working. Never show such a link while an admin acts as the
user.

### Unread state

Unread items in a list get a small accent dot before the title (`size-2 rounded-full bg-accent`,
plus an `sr-only` "Lukematon") and a bold title; read titles are `font-semibold`. Don't use colour
or weight alone.

## Dark mode and locales

- Every page must work in light and dark. Check the `*.fi.dark.png` screenshot variants.
- Every page must hold up in fi, sv and en. Finnish and Swedish strings run longer, so let titles and buttons wrap (`flex-wrap`, `wrap-break-word`) instead of truncating actions.
- Write strings as `t("camelCaseKey", "Finnish default")`. Put the text in all three of `client/messages/{fi,sv,en}.json`.

## Accessibility

- Use semantic headings (one h1 per page, from `PageHeader`) and landmarks (`nav` with `aria-label`).
- Icon-only buttons need `aria-label`.
- Live feedback goes in `<output>` or `role="status"`. `Callout` uses `role="alert"` for danger and `role="note"` otherwise.
- Never convey meaning by colour alone. Text contrast follows the token pairs above.
