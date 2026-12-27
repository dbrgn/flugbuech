# ADR 4: Currency of Costs

- **Status:** Accepted, implemented in
  [#335](https://github.com/dbrgn/flugbuech/pull/335)
- **Date:** 2026-12-28

This is an architecture decision record (arc42, section 9). It records the
decisions and their reasons at the time; it is not updated with later changes
to the system.

## Context

Gliders and glider events (ADR 1) have an optional cost, stored as a whole
number "in the user's own currency". Flugbuech doesn't know that currency, so
it can only show "4200". That is ambiguous when a pilot buys or services a
glider abroad, or moves to another country.

## Decision

### A currency next to each cost

- `gliders` and `glider_events` get a nullable `cost_currency` with an ISO 4217
  code. A currency without a cost is not allowed.
- A cost without a currency is valid and means "unknown". The API accepts it,
  since such costs exist and their gliders and events must stay editable. The
  forms require a currency for every new or changed cost.
- Costs stay whole numbers.

### Only the format is validated

The backend and the database only check for three uppercase letters. The list
of currencies, their names and the formatting of amounts come from the
browser's `Intl` API.

Amounts are formatted for the locale of the browser, not for the app language,
since the format depends on the country: "CHF 4'200" in Switzerland, but
"4.200 CHF" in Germany.

### Default currency per user

Users can set a default currency in their profile. It is only used to
preselect the currency of new costs. Changing it never changes existing
costs.

### Existing costs are never labelled silently

The migration leaves existing costs without a currency. On the profile page,
pilots can assign their default currency to all costs without one, as a
separate, explicit step.

### No conversion and no sums

Costs in different currencies are neither converted nor summed.

## Consequences

- Flugbuech has no currency list or exchange rates to maintain.
- Clients that bypass the forms can store a well-formed code that doesn't
  exist. It is shown as is.
- Everything that shows costs has to handle an unknown currency.
- Which currencies are offered, and how they are named, depends on the
  browser.
- Other kinds of costs added later need their own currency column.

## Alternatives Considered

- **A currency list in the backend:** stricter, but it would drift from the
  browser's list, so that the server could reject a currency that the form
  offers. Rejected.
- **A separate table for costs:** reusable for other kinds of costs, but needs
  joins, a data migration and cleanup on deletion. Rejected as too much for
  two fields.
- **Setting the currency of existing costs automatically** when the default
  currency is set: saves a step, but mislabels the costs of pilots who
  changed currency. Rejected.
