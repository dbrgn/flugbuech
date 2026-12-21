# ADR 1: Glider Maintenance Events and Next-Inspection Reminders

- **Status:** Accepted, implemented in
  [#310](https://github.com/dbrgn/flugbuech/pull/310)
- **Date:** 2026-12-20

This is an architecture decision record (arc42, section 9). It records the
decisions and their reasons at the time; it is not updated with later changes
to the system.

## Context

Pilots need a maintenance and incident history for each glider, and they need
to know when the next inspection is due.

Manufacturers specify inspection intervals relative to the last inspection,
e.g. "every 24 months or 150 flight hours, whichever comes first" (Advance,
Niviuk, Gin, Icaro, Dudek). The first interval may differ from later ones.
After the warranty, some manufacturers accept an inspection by a flight
school, workshop or independent check company instead of an official one;
others don't. Flugbuech cannot know which rules apply to a glider.

Flights in Flugbuech may lack a date, or have a date but no launch or landing
time (see `docs/superpowers/specs/2026-12-03-date-without-time-design.md`). A
flight without a date can't have times.

## Decision

### One event model for all kinds of events

All events of a glider are stored in one `glider_events` table, with a type,
a date, optional notes, and type-specific optional fields. One model and one
UI avoid separate workflows that duplicate the same fields.

| Type (API identifier)     | Performed by, cost | Linked flight | Next-inspection intervals |
|---------------------------|--------------------|---------------|---------------------------|
| `official_inspection`     | yes                | no            | yes                       |
| `professional_inspection` | yes                | no            | if marked as qualifying   |
| `self_inspection`         | no                 | no            | no                        |
| `repair`                  | yes                | no            | no                        |
| `tree_landing`            | no                 | yes           | no                        |
| `other_incident`          | no                 | yes           | no                        |
| `other`                   | yes                | no            | no                        |

- Only inspections by others, repairs and other events are performed by
  someone and have a cost. The costs of an incident's damage belong to a
  separate repair event.
- Only incidents happen during a flight, so only they can link one.
- The allowed fields are enforced by the API and by database constraints.

### Next inspection from the latest qualifying inspection

- Official inspections always qualify. Professional inspections qualify only
  when the pilot explicitly marks them as "counts toward the next inspection";
  Flugbuech doesn't infer warranty or manufacturer rules.
- A qualifying inspection stores the intervals of the manual or inspection
  report: months (1 to 120) and/or flight hours until the next inspection.
  Each inspection stores its own intervals, so differing first and later
  intervals need no special handling.
- The latest qualifying inspection (by date, then ID) alone determines the
  next inspection. If it has no intervals, there is no reminder, even if an
  older inspection had some.
- The due date is the inspection date plus the months, clamped to the end of
  the month (2024-02-29 + 24 months = 2026-02-28). It is derived when reading
  and must not be after 9999-12-31; the API rejects intervals that would.
- The inspection is due as soon as either interval is reached.
- Gliders with an "until" date are no longer owned and show no reminder.

### Flight hours since the inspection

- Only flights with a launch date after the inspection date count. Flights on
  the inspection day are excluded, since they may have happened before the
  glider was handed in. A flight on the day the glider is picked up is
  therefore missed, which can make the reminder slightly late.
- The hours are incomplete if any of these flights lacks a launch or landing
  time. Known hours that already reach the interval still make the
  inspection due.

### Flights without a date

Flights without a date are treated differently depending on what is
calculated:

| Calculation                     | Flights without a date                       |
|---------------------------------|----------------------------------------------|
| Yearly statistics               | Ignored (year unknown), noted separately     |
| All-time glider hours           | Make the hours incomplete (duration unknown) |
| Hours since the last inspection | Ignored (unknown whether after it)           |

### Deletion

Deleting a glider deletes its history; the user interface warns about this.
Deleting a flight only removes the link from its events.

## Consequences

- Pilots can enter the intervals from their manual or inspection report as
  they are, without calculating totals.
- Reminders are advisory. The pilot decides whether a professional inspection
  qualifies.
- Due dates and flight hours since the inspection are not stored, but derived
  in the glider statistics query. Editing or deleting an inspection
  immediately changes the reminder, and there is nothing to keep in sync.
- The glider list depends on the new table, so the migration has to be applied
  before the new backend serves requests.
- Per-glider default intervals (e.g. from the manufacturer) can be added later
  to prefill the form, without changing the meaning of stored events. Document
  uploads can be added as a separate table referencing events.

## Alternatives Considered

- **Total flight hours instead of intervals** ("next inspection at 262 h"):
  avoids counting flights since the inspection, but pilots would have to add
  up the hours themselves, and the total would depend on every flight ever
  logged in Flugbuech. Rejected.
- **Per-glider interval settings first:** convenient, but manufacturer rules
  vary too much for a first version, and it would delay the history.
  Deferred.
- **Counting flights on the inspection day:** errs towards an earlier
  reminder, but counts flights made before the glider was handed in.
  Rejected.
- **Separate models for inspections, repairs and incidents:** would duplicate
  the same fields, forms and lists. Rejected.
