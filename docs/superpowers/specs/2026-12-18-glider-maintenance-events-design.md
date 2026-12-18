# Glider Maintenance Events

## Intent

Pilots need a maintenance and incident history for each glider. The history
should cover official inspections, professional inspections, self-inspections,
repairs, and incidents. It should also answer a forward-looking question:
**when is the next required inspection due, either by calendar time or by
accumulated flight time?** After warranty, an explicitly marked professional
inspection may take the place of an official one.

## Goals

- Keep a chronological history of maintenance and incident events per glider.
- Support official inspections, professional inspections, self-inspections,
  repairs, tree landings, and other incidents in one consistent model and UI.
- Record the event date, type, notes, cost, and person or organisation that
  performed the work.
- Optionally link an event to a flight, for example a tree landing to the
  flight during which it happened.
- Let an official inspection record a next threshold in calendar months and/or
  total accumulated flight hours.
- Let a professional inspection explicitly count toward the next inspection
  and, when marked this way, carry the same threshold fields.
- Show upcoming and reached next-inspection thresholds on the glider list,
  using whichever comes first, for gliders the pilot still owns.
- Add, edit, and delete events from a per-glider history view.
- Preserve user isolation and validate ownership of gliders and linked
  flights.

## Non-goals

- Per-glider interval defaults, warranty tracking, or manufacturer-specific
  rules yet. The data model must allow these to prefill eligibility and event
  thresholds in a later enhancement.
- Document or photo uploads yet. The model must support adding them later.
- Email, push, or other external notifications.
- Maintenance records for equipment other than gliders.
- Automatically inferring incidents from flight data.
- Requiring every event to have a linked flight.
- Importing or exporting maintenance events through the existing flight CSV
  functionality.

## Anti-goals

- Modeling checkups, repairs, and incidents as unrelated workflows that
  duplicate the same fields and UI.
- Treating every professional inspection as a replacement for an official one,
  or any self-inspection as an inspection that resets the next threshold.
- Inferring warranty expiry or whether a professional inspection is accepted
  in place of an official one.
- Hiding incomplete flight-time data or presenting known accumulated hours as
  an exhaustive total.
- Adding upload fields or placeholder storage before document uploads are
  actually implemented.

## Constraints

- Follow the existing Diesel/Rocket backend and SvelteKit frontend patterns.
- All new user-facing text must be translated into every supported locale,
  using the existing translation conventions.
- Update the seed data when the new models affect it.
- Add the feature to the unreleased changelog and, because it is a
  significant user-facing feature, the translated start-page news.
- Existing flights and gliders must remain valid after migration.

## Approaches

### One general event timeline with forward-looking thresholds (selected)

Use a common event model with a type, shared metadata, and an optional flight
link. Official inspections and professional inspections explicitly marked as
counting toward the next inspection also have optional next-inspection
thresholds: a number of months and a total glider flight-hour value. The most
recent qualifying event determines the next threshold. The user approved this
approach and its terminology.

This matches actual inspection rules without needing historical baselines.
Both limits can coexist, and whichever is reached first determines the
reminder. Future per-glider defaults can prefill these fields without changing
the stored event semantics.

### Derived intervals since the last inspection

Store "24 months / 100 hours since inspection" and calculate hours from
flights following the event. The month calculation would be natural, but the
hour calculation would require a baseline and rules for same-day and missing
historical flights. The user explicitly wants a forward-looking next total
threshold instead, so this approach is rejected.

### Per-glider inspection settings first

Configure required intervals on each glider and derive all next thresholds
from those settings. This is appropriate for a later convenience enhancement
but would delay the basic history, and manufacturer rules are more varied
than the current feature needs.

## User Experience

Each glider gets a **History** view, linked from the glider list. The view
shows dated events in reverse chronological order, with translated event-type
labels and their details. From there, the user can add, edit, and delete
entries.

The event types are:

- **Official inspection:** a legally or manufacturer-required inspection.
- **Professional inspection:** performed by a flight school, workshop, or
  independent check company without official status.
- **Self-inspection:** performed by the pilot.
- **Repair**
- **Tree landing**
- **Other incident**

"Non-official" is explanatory text for professional inspections, not part of
the short label. Avoid "informal", "private", "independent", or
"non-certified", which could imply carelessness, ambiguity, or lack of
qualifications.

A professional inspection does not have to occur after warranty for every
glider; eligibility depends on its manufacturer's rules. The user explicitly
marks qualifying events rather than Flugbuech asserting warranty compliance.

Every event form contains:

- **Type:** required, one of the six types above.
- **Date:** required.
- **Performed by:** optional free text for a person, workshop, school, or
  inspection body. This is not a reference to a Flugbuech user.
- **Cost:** optional non-negative integer in the user's own currency, matching
  the existing glider cost convention.
- **Notes:** optional free text.
- **Linked flight:** optional and limited to flights owned by the user and
  associated with this glider. A flight that was linked earlier and later
  moved to another glider stays selectable for that event.

An **official inspection** additionally shows:

- **Months until next inspection:** optional whole number from 1 to 120. This
  is not an absolute date input and has no automatic 24-month default.
- **Next inspection due at total flight hours:** optional positive whole
  number. This is a forward-looking total for the glider, not hours since the
  inspection and not an interval.

A **professional inspection** instead first shows **Counts toward the next
inspection**. When checked, it shows the same two optional fields. When
unchecked, it cannot carry thresholds and does not affect the reminder.
Unchecking it clears its thresholds.

Self-inspections and other event types do not show or store the eligibility
mark or threshold fields. Changing an inspection to an ineligible type clears
both thresholds. A qualifying inspection can supply both thresholds, either
one, or neither.

The **latest qualifying inspection**, ordered by event date and then ID, is
the only event that determines the next threshold. Official inspections always
qualify; professional inspections qualify only when explicitly marked. If the
latest qualifying inspection supplies neither value, there is no next-
inspection reminder; this clears any threshold on an older qualifying event.
Editing or deleting that event therefore can change the displayed threshold.
Self-inspections and unmarked professional inspections never affect it.

### Next-inspection display

The glider list gains a **Next inspection** column. It is not labelled
specifically "official" because a marked professional inspection can be its
source. Derive the calendar due date by adding the stored number of calendar
months to that qualifying inspection's event date. Calendar arithmetic clamps
to the last day of the target month when necessary: 2024-02-29 plus 24 months
becomes 2026-02-28.

Omit the reminder (show a dash) for gliders that are no longer owned, i.e.
that have an "until" date, consistent with the glider form ("leave empty if
you still have it"). Their history and stored thresholds stay unchanged and
visible in the history view, and the API still returns their next-inspection
information.

Display whichever thresholds the latest qualifying inspection supplies:

- Calendar: the derived ISO date, or an equivalent localized date.
- Flight time: known current accumulated hours versus the configured total
  hour threshold, for example "126 / 150 h".

Known accumulated hours use the glider's existing flight-time statistics.
Do not compute a separate baseline or exclude flights before the inspection.
The comparison is based on stored seconds to avoid rounding errors.

The inspection is due as soon as either threshold is reached:

- The derived due date is earlier than or equal to the current local calendar
  date.
- Known accumulated seconds are greater than or equal to the total-hour
  threshold multiplied by 3600.

Distinguish **due** from **overdue** where practical: a date equal to today is
due but not overdue, as are flight time exactly at the threshold. Highlight
the reason(s) that have been reached. Historical dates and hour totals are
allowed, so imported records can immediately be due or overdue.

When any flights of the glider have a date but lack launch or landing time,
annotate the flight-time threshold as **incomplete**. Flights without a date
are ignored, so that a single undated flight doesn't mark every future
reminder as incomplete. Present the known
value as a minimum ("at least 126 / 150 h" or an indication such as "126+
/ 150 h"). Exact current hours and an exact estimate of whether an unreached
hour threshold has truly been reached are unknowable in that case. However,
if known hours already reach the threshold, show it as due despite the
incomplete total.

## Data and API Design

Add a glider-event table owned indirectly through its required glider
reference. An event contains:

- ID and glider ID
- Event type and event date
- Optional performer, cost, and notes
- Optional flight ID
- A boolean professional-inspection mark for counting toward next inspection
- Optional next-inspection months and next-inspection total flight hours

Use stable API identifiers `official_inspection`, `professional_inspection`,
`self_inspection`, `repair`, `tree_landing`, and `other`. Store the
month and hour thresholds as positive integers. Enforce in both database and
API that the eligibility mark is allowed only on professional inspections and
that thresholds occur only on officials or marked professionals. Do not store
a derived due date or a "seconds since inspection" baseline.

The glider-list response includes next-inspection information derived from
the latest qualifying inspection (official by definition, professional only
when marked), alongside existing aggregate seconds and the `secondsComplete`
flag. Consumers need not find or parse history events to
display reminders.

Add authenticated API endpoints for listing, creating, updating, and deleting
events for a glider, and for listing the flights of a glider that can be
linked. Every endpoint verifies glider ownership. The event list includes a
short reference to each linked flight (ID, number, launch date), so that
consumers don't need to load the user's whole flight list. Creating a flight
link, or changing it, verifies both flight ownership and that the flight is
associated with the same glider. An unchanged link stays valid when the flight
was moved to another glider in the meantime. Invalid or inaccessible records
must not allow cross-user access.

Deleting a glider deletes its event history; the deletion dialog warns about
this. Deleting a linked flight clears the flight reference but preserves the
maintenance event.

### Future document uploads

Document uploads are explicitly deferred. Stable event IDs and a general
event table allow a later `glider_event_documents` table with a required
`event_id` foreign key, `ON DELETE CASCADE`, and one-to-many attachments per
event. File/blob storage, metadata, authorization, upload endpoints, size
limits, and UI will be designed with that later feature; no placeholder
columns or endpoints are added now.

### Future per-glider defaults

The current event fields represent the actual next threshold chosen at an
inspection. Later manufacturer- or user-specific settings can supply form
defaults, including warranty-/manufacturer-dependent professional-inspection
eligibility, without migrating existing events or changing their meaning.
Explicit stored eligibility preserves the user's historical choice even if
such defaults later change.

### Possible derived historical values

A separate future extension could show read-only retrospective values, such
as accumulated flight hours since a selected inspection or time elapsed since
that event. These would be derived for information only, not stored as the
next-inspection threshold and not used to change its meaning. Their treatment
of same-day flights and incomplete historical flight times can be designed
with that extension; they are not part of the current implementation.

## Validation and Error Handling

- Event date and type are required.
- Cost cannot be negative.
- Next-inspection months and total flight hours must be positive whole
  numbers when supplied. Months are limited to 120 (ten years), enforced by
  the API and the database, so that typos cannot produce due dates that
  cannot be represented.
- The `countsForNextInspection` mark is valid only on professional
  inspections and defaults to false.
- Both next-inspection fields are valid only on official inspections or
  professional inspections marked as counting toward next inspection.
- A newly linked flight must exist, belong to the current user, and use the
  current glider.
- Users cannot view or modify another user's event history.
- Deleting an event requires confirmation, consistent with existing deletion
  flows.

No rule requires a derived due date to be in the future, nor the total-hour
threshold to exceed current hours: pilots may enter historical records
exactly as they occurred, and reached thresholds are intentionally visible.

## Builder Decisions

The implementation may choose the precise database representation of event
types, route shapes, query strategy, reusable form components, and linked-
flight selector UI, following existing project conventions. The selected event
model and behavior above are fixed; these implementation details do not change
what the user sees or records.

## Verification

Backend tests cover CRUD operations, all event types, validation of cost and
both threshold fields, professional-inspection eligibility, latest-qualifying-
inspection selection, calendar-month clamping, flight-link validation,
ownership boundaries, and deletion
behavior. Tests also cover flights with unknown launch/landing times and a
newer qualifying inspections, including marked professionals, clearing an
older reminder while unmarked professionals leave it intact.

Frontend tests cover eligibility and conditional threshold fields, clearing
them when an event ceases to qualify, history rendering, month/hour threshold
display, due/overdue and incomplete-flight-time states, and omitted reminders
for gliders that are no longer owned. Test calendar behavior without UTC parsing and
hour comparisons below, exactly at, and above the threshold.

Run the backend test suite and frontend typechecker, linter, formatting, and
unit/integration tests according to their existing CI commands. Verify the
migration and seeded demo data, and manually check the main history and
next-inspection flows.
