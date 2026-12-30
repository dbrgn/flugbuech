# Flugbuech

The Flugbuech (Swiss German for "flight book") application serves as a flight
book / log for free flight pilots (paragliding, hang gliding).

Please see the `README.md` file for more information.

## Build & Commands

### Backend

- Run dev server: `cargo run`
- Run tests: `cargo test`

### Frontend

Located in the `frontend/` directory.

- Run dev server: `npm run dev`
- Run typechecker: `npm run check`
- Run linter: `npm run lint`
- Run unit tests: `npm run test:unit`
- Run integration tests: `npm run test:integration`

## Architecture

### Core Technologies

- **Language**: Rust (backend), TypeScript (frontend)
- **UI Framework**: Svelte
- **Architecture**: Backend with REST API, frontend with SvelteKit
- **Maps**: MapLibre SDK
- **Build System**: Cargo (backend) and Vite (frontend)

## Code Style

- Follow Rust and TypeScript coding conventions
- Backend: Apply Rust code style using `cargo fmt`
- Frontend: Apply Prettier code style using `npm run format`
- Avoid deeply nested logic by using early returns for error cases
- Write clean, high-quality code with concise comments and clear variable names
- Backend: When adding a model to `src/models.rs`, document every field with
  rustdoc. `New<Model>` insert structs are exempt, since they largely
  duplicate the model's fields.
- Frontend: Document every prop of a Svelte component with JSDoc, even if it
  seems self-explanatory
- Frontend: Import from `src/lib` via `#lib/...` with an explicit file extension
  (e.g. `#lib/auth.ts`), since subpath imports don't resolve extensions
- Frontend: Match unions exhaustively. End `switch` statements that don't
  return in every case with `default: unreachable(x)`, and `{#if}` chains in
  markup with `{:else}{unreachable(x)}` (or `{:else if x !== undefined}`, if
  `x` may be undefined)
- Frontend: Use the number types in `#lib/number-types.ts` (`u53` for counts,
  `i53` if negative values are possible, `f64` for fractions and number inputs)
  instead of `number`. They are plain aliases: check API responses with the
  matching schemas, e.g. `numeric.u53()` from `#lib/zod-helpers.ts`, and use
  `u53` there only if the source guarantees it.
- Frontend: Give every entity its own ID type and schema in `#lib/ids.ts`. IDs
  are created by parsing them with the schema (or `parseIdParam` for route
  parameters), `tag` is only used in `ids.ts` and in tests.

## Commits

- Subject line: imperative, at most 72 characters, no trailing period
- Blank line between subject and body
- Wrap the body at 72 columns, indenting continuation lines of bullet points

## Security

- Never commit secrets or API keys to repository

## Decisions

Whenever there is a situation where you need to choose between two approaches,
don't just pick one. Instead, ask.

This includes:

- Choosing between two possible architectural approaches
- Choosing between two libraries to use

...and similar situations.

## Specific Hints

### Seed Command

The `seed` binary must be checked and potentially updated when changing the models, schema, or
anything that could affect the seed data.

### Nginx Routes

`npm run build` regenerates `nginx-dynamic-routes.conf` from the SvelteKit
routes (routes that aren't prerendered, e.g. `/flights/[id]/edit`). Commit it
when adding, removing or renaming such routes, CI checks that it's up to date.

### Translations

Translations live in `frontend/src/translations/<locale>/translation.json`,
with English as the base translation. Supported locales are English (`en`),
German (`de`), Spanish (`es`), French (`fr`), Italian (`it`) and Esperanto
(`eo`). When adding or changing a translation key, update all locales.

- Use informal, simple language and a friendly tone (e.g. "du" in German,
  "tu" in French, Italian and Spanish)
- French and Italian use the Swiss variants (e.g. "déclaration de protection
  des données", guillemets «…» and no space before `?`, `!`, `:` and `;`)
- Keep placeholders (`{name}`), ICU plurals and numbered tags (`<1>…</1>`)
  intact

### Changelog and News

Add all changes to the `[Unreleased]` section of `CHANGELOG.md`. Significant
user-facing changes additionally get an entry in the news section of the start
page (`frontend/src/routes/+page.svelte`, translated in
`frontend/src/translations/`). See the "Versioning and Releases" section in
`README.md` for details, and `RELEASING.md` for the release checklist.
