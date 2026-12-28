# ADR 3: Number Types and ID Newtypes in the Frontend

- **Status:** Accepted
- **Date:** 2026-12-28

This is an architecture decision record (arc42, section 9). It records the
decisions and their reasons at the time; it is not updated with later changes
to the system.

## Context

In the frontend, every number and every ID has the type `number`. The types
don't tell whether a value may be negative or fractional, and the compiler
doesn't notice when a glider ID is passed instead of an event ID, although some
functions take three IDs in a row.

[Threema Desktop](https://github.com/threema-ch/threema-desktop/) (AGPLv3) has
helpers for both, which are proven in a large code base. Flugbuech already uses
some of its other helpers.

## Decision

### Number types

- The aliases `u8`, `u53`, `i53` and `f64` replace `number`, which is banned
  by a lint rule. Aliases, type guards and `ensure` functions are ported from
  Threema Desktop.
- They are plain aliases, so the compiler does **not** prevent passing a
  fraction as `u53`. Distinct types would require a cast after every
  calculation.
- The values are checked at runtime instead, when parsing API responses, with
  Zod schemas based on the type guards. The schemas use `refine` instead of
  converting with the `ensure` functions, since Zod doesn't catch errors thrown
  in a transform, and the error would not mention the invalid field.
- A field is only declared as `u53` if the source guarantees it.
  Otherwise, a page could fail to load because of existing data.

### ID newtypes

- Every kind of entity gets its own ID type, based on `WeakOpaque` and `tag`
  from Threema Desktop. IDs are created by parsing, not by casting.
- These are distinct types: the compiler rejects swapped IDs and plain numbers.

## Alternatives

- **Zod's `.brand()` for the IDs:** less code, as schema and type are defined
  together, but it ties the ID types to Zod.
- **Newtypes for all numbers:** safer, but every calculation would need a cast.
- **Only documenting the ranges in comments:** not enforced anywhere.

## Consequences

- Invalid numbers from the API are reported with the name of the field, where
  they were silently displayed before.
- New code has to choose a number type, and new entities need an ID type.
