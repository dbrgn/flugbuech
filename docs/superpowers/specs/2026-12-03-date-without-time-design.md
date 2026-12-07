# Flights With a Date but Without (All) Times — Design

Issue: [#74 Allow entering dates without times](https://github.com/dbrgn/flugbuech/issues/74)

## Intent

Pilots often know on which day they flew, but not when they launched or
landed (old logbooks, flights without a vario, forgotten times). Today
Flugbuech forces an all-or-nothing choice: either date, launch time **and**
landing time, or nothing. A pilot who knows only the day has to either invent
times or drop the date, which then removes the flight from all yearly
statistics.

The goal is to record exactly what the pilot knows, without fake values.

## Goals

- These combinations are valid:
  - nothing (no date, no times) — as today
  - date only
  - date + launch time
  - date + landing time
  - date + launch time + landing time
- A time without a date is **invalid**.
- If both times are given and the landing time is earlier than the launch time,
  the landing happened on the **next day** (flight across UTC midnight).
- Flights with a date (with or without times) count in all per-year stats
  (flight count, hike&fly count, distance) and are sorted by date.
- Flight duration / flight-time stats only use flights that have both times.
- The database enforces consistency (see constraints below).

## Non-Goals

- No switch to local time. All times stay **UTC**, as today (form, detail
  view "UTC" label, CSV `*_utc` columns, IGC data). A local-time model would be
  a separate issue.
- No separate landing date input in the UI. Midnight crossings are inferred.

## Anti-Goals

- Placeholder values (e.g. 00:00) that mean "unknown". Unknown is `NULL`.
- Logic that every reader must remember (e.g. "check a flag before using
  `launch_time`"). Stored values must be correct on their own.
- Duplicated date/time combination logic in several places on the backend.

## Constraints

- PostgreSQL via Diesel, existing column types `launch_time` /
  `landing_time` are `timestamptz NULL`.
- Existing data must migrate without loss. Existing flights *usually* have
  either both timestamps or none, but between 2019-09 and 2020-09 the backend
  all-or-nothing check was broken (`date_parts < 0 && ...`, fixed in
  76a335b), so production may contain flights with only a launch time or only
  a landing time. The migration must handle those.
- The seed binary (`src/bin/seed.rs`) must be updated alongside model/schema
  changes (see `AGENTS.md`).

## Approaches Considered

**A. Add `launch_date DATE` next to the existing timestamps (chosen).**
`launch_date` is a denormalized copy of the date, stored to allow date-only
flights and simple date-based queries. Timestamps keep their type; duration
SQL (`landing_time - launch_time`) keeps working because a midnight-crossing
landing is stored with the next day's date. Consistency is enforced by
CHECK constraints. Trade-off: the date is stored redundantly.

**B. Split into `launch_date DATE`, `launch_time TIME`, `landing_time TIME`.**
No redundancy and matches the form/CSV shape, but every duration query needs
"+24h if negative" logic and the API must reassemble timestamps. Larger change
for the same result.

**C. Keep timestamps, add "time known" flags (proposed in the issue).**
Needs two flags now (either time can be missing), unknown times stored as
00:00. Every query and view must check the flags or it silently shows fake
times / counts fake durations. Rejected as the most error-prone.

The maintainer chose **A**, on the condition that the DB enforces the
denormalized invariants.

## Design

### Database

New migration (e.g. `migrations/2026-12-03-000000_flight-launch-date/`).

`up.sql`, in this order:

1. `ALTER TABLE flights ADD COLUMN launch_date DATE NULL;`
2. Backfill: `UPDATE flights SET launch_date = (COALESCE(launch_time, landing_time) AT TIME ZONE 'UTC')::date WHERE launch_time IS NOT NULL OR landing_time IS NOT NULL;`
   (`COALESCE` covers legacy flights with only a landing time.)
3. Fix existing midnight crossings (the old code stored both times on the same
   date, so `landing_time < launch_time` means the landing was the next day):
   `UPDATE flights SET landing_time = landing_time + interval '24 hours' WHERE launch_time IS NOT NULL AND landing_time IS NOT NULL AND landing_time < launch_time;`
4. Add the constraints:

```sql
-- A time requires a date
ALTER TABLE flights ADD CONSTRAINT flights_time_requires_date
  CHECK (launch_date IS NOT NULL OR (launch_time IS NULL AND landing_time IS NULL));

-- Launch time lies on launch_date (UTC)
ALTER TABLE flights ADD CONSTRAINT flights_launch_time_matches_date
  CHECK (launch_time IS NULL OR (launch_time AT TIME ZONE 'UTC')::date = launch_date);

-- Landing time is consistent with the known data
ALTER TABLE flights ADD CONSTRAINT flights_landing_time_consistent
  CHECK (landing_time IS NULL OR (
    CASE WHEN launch_time IS NULL
      THEN (landing_time AT TIME ZONE 'UTC')::date = launch_date
      ELSE landing_time >= launch_time AND landing_time < launch_time + interval '24 hours'
    END));
```

Notes:
- Together, constraints 2 and 3 mean the landing is on `launch_date` or the
  following day, and only on the following day when it is after a known
  launch time.
- Without a launch time, a landing time is always on `launch_date` (a crossing
  can't be inferred; accepted as a rare edge case).
- `landing_time = launch_time` (zero duration) is allowed so that odd existing
  data doesn't break the migration.
- `AT TIME ZONE 'UTC'` makes the checks independent of the session time zone.

Before deploying, run this against production to spot surprises early
(our call, cheap insurance):

```sql
SELECT launch_time IS NOT NULL AS has_launch,
       landing_time IS NOT NULL AS has_landing,
       count(*)
  FROM flights GROUP BY 1, 2;
```

And this one to see how many flights the midnight-crossing fix (step 3)
will touch, so the shifted landings can be eyeballed before and after:

```sql
SELECT id, user_id, launch_time, landing_time,
       landing_time + interval '24 hours' - launch_time AS new_duration
  FROM flights
 WHERE launch_time IS NOT NULL
   AND landing_time IS NOT NULL
   AND landing_time < launch_time
 ORDER BY launch_time;
```

`new_duration` should look like a plausible flight (minutes to a few hours);
a value close to 24 hours points to a data-entry error rather than a real
midnight crossing. Operators of each deployment should run both queries and
correct such entry errors by hand before migrating; the migration applies the
next-day rule to every remaining row and does not special-case anything.

`down.sql`: drop the three constraints, then drop `launch_date`. The shifted
landing times stay shifted; that is harmless because they are correct
timestamps.

Update `src/schema.rs` (`launch_date -> Nullable<Date>`).

### Backend: single combination helper

Add one pure function, e.g. in `src/flights.rs` or a small new module
(builder's call):

```rust
/// Combine a UTC date and optional UTC times into stored timestamps.
/// If both times are given and landing < launch, landing is on the next day.
fn combine_date_and_times(
    date: NaiveDate,
    launch: Option<NaiveTime>,
    landing: Option<NaiveTime>,
) -> (Option<DateTime<Utc>>, Option<DateTime<Utc>>)
```

The date is non-nullable, so "time without date" cannot reach the helper and
it is infallible. Each caller checks for that case itself and reports it in
its own way (form: `Err` for the whole request; CSV import: a row warning).
Without a date, the caller stores no date and no times; with a date, it
stores the date as `launch_date` and the helper's result as the timestamps.

Unit tests cover all time combinations, the midnight rule, and equal times.

Callers:
- `FlightAddUpdateForm::into_new_flight` (`src/flights.rs`): return an error
  if a time is given without a date; replace the "all three or none" check and the two `DateTime::from_naive_utc_and_offset`
  blocks.
- `flight_process_date_time` (`src/csv/import.rs`): replace the "all three or
  none" warning with a "time without date" warning; still warn on unparsable
  dates/times; use the helper. A date-only row now keeps its date (today it is
  silently dropped).

### Backend: models, API, updates

- `Flight` and `NewFlight` (`src/models.rs`): add
  `launch_date: Option<NaiveDate>` (field order must match the schema for
  `Queryable`).
- Flight update (`src/flights.rs` ~L592): copy `launch_date` too.
- API responses `ApiFlightListItem` and `ApiFlight`: add
  `launch_date: Option<NaiveDate>` (serialized as `"YYYY-MM-DD"`,
  `skip_serializing_if = "Option::is_none"`).
- Duration calculation in the list and detail endpoints is unchanged (needs
  both times). The existing "negative duration → None" branch becomes
  unreachable but is harmless.

### Backend: queries and stats (`src/data.rs`)

- `get_flights_for_user`, `get_flight_numbers_for_user`: order by
  `number DESC NULLS FIRST, launch_date DESC NULLS FIRST, launch_time DESC NULLS FIRST`,
  i.e. Postgres' default for `DESC`, matching today's behavior. Our call.
- Per-year stats (`get_flight_count_per_year_for_user`,
  `get_hikeandfly_count_per_year_for_user`, `get_flight_time_per_year_for_user`,
  `get_flight_distance_per_year_for_user`): group by
  `date_part('year', launch_date)` and filter `launch_date IS NOT NULL`. The
  flight-time sum already ignores rows where either time is `NULL`.
- `get_flight_count_without_launch_time` → rename to
  `get_flight_count_without_date`, filter on `launch_date IS NULL`. Rename the
  stats API field `flights_without_launch_time` → `flights_without_date`
  (frontend `routes/stats/api.ts` and `+page.svelte` follow) and adjust the
  `prose--warning-flights-without-time` text (en + de) to say "without date".
- Glider stats (`get_gliders_with_stats_for_user`,
  `get_glider_with_stats_by_id`): unchanged; `seconds_complete` already
  requires both times.

### CSV

- Export (`src/csv/export.rs`): `date` comes from `launch_date`. Time columns
  unchanged (`HH:MM:SS`). A midnight-crossing landing exports only its time,
  which round-trips correctly through the import's midnight rule.
- Import: see helper above. The import preview (`ApiCsvFlightPreview` in
  `src/csv/import.rs` and its schema in
  `frontend/src/routes/flights/import/csv/api.ts`) gets a `launch_date` field
  so date-only rows are shown and imported; the import insert sets it. Update the CSV import help page
  (`frontend/src/routes/flights/import/csv/+page.svelte`) to state that times
  are optional and that a time requires a date.
- Add/adjust tests in `export.rs` and `import.rs` for date-only and one-time
  rows and for the midnight rule.

### Frontend

- `routes/flights/api.ts`: add `launchDate` (date string) to the flight
  schemas. The submit type already has `launchDate`/`launchTime`/`landingTime`.
- `FlightForm.svelte`:
  - Initialize `launchDate` from `flight.launchDate` (not from `launchTime`).
  - Validation: only error when a time is set and the date is empty
    (`flight.error--date-empty`). Remove the "time required" errors and the
    `TODO(#74)` comment; drop the now-unused
    `flight.error--launch-time-empty` / `flight.error--landing-time-empty`
    translation keys.
  - Duration display already handles midnight (+1440 min); keep it.
- List (`routes/flights/+page.svelte`) and detail
  (`routes/flights/[id]/+page.svelte`): show the date from `launchDate`.
  Treat `launchDate` as a plain `YYYY-MM-DD` string and display it directly
  (don't parse it into a `Date` in the browser's time zone, which can shift
  it by a day). Our call. The
  detail view keeps showing each time individually only when present.
- Run `npm run check`, `npm run lint`, `npm run format`, unit tests.

### Seed

`src/bin/seed.rs`: set `launch_date: Some(day)` for every generated flight
(UTC date of the launch, i.e. derived from `launch_time` where present), and
replace the single `has_times` switch with a mix of: all times (most),
date only, launch time only, landing time only. Ensure generated values
satisfy the constraints (e.g. compute `launch_date` from the UTC
`launch_time`, since the seed subtracts a UTC offset).

### Tests

- Unit tests for the combination helper, plus caller tests for the
  "time without date" error (form) and warning (CSV import).
- Existing backend tests that build `NewFlight`/`Flight` values
  (`src/gliders.rs`, `src/csv/export.rs`, `src/csv/import.rs`) need
  `launch_date`.
- A DB-level test (if the existing test utilities allow it) that inserting an
  inconsistent row fails with a constraint error.
- Frontend integration tests, if any cover the flight form, for the new
  validation.

## Left to the Builder

- Where the combination helper lives and its exact signature.
- Exact migration directory timestamp.
- Whether to add a news entry (the project has news entries for user-facing
  features; likely yes).
- Exact wording of updated translations (en + de).
