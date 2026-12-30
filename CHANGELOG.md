# Changelog

All notable changes to Flugbuech are documented in this file.

The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A single
version covers both the backend and the frontend.

Possible subsections per release: Added, Changed, Deprecated, Removed, Fixed,
Security.

## [Unreleased]

### Added

- Import flights from XContest with a bookmarklet: On an XContest flight page,
  it opens the form for adding a flight, prefilled with the IGC file, comment,
  scored distance, track type and URL

### Changed

- Optimize mobile layout of glider list for smaller screens

### Fixed

- When logged out, the form for adding a flight is now shown after the login,
  instead of the flight list

## [1.3.0](https://github.com/dbrgn/flugbuech/tree/v1.3.0) - 2026-12-30

The main new thing in this release is significantly improved glider management:
More fields to add to your gliders, maintenance events and document uploads,
and the introduction of currencies.

Based on the maintenance records, you get a reminder for the next inspection in
your glider list.

### Added

- Maintenance history per glider, with official, professional and
  self-inspections, repairs, tree landings and other incidents, optionally
  linked to a flight
- The acquisition and end of ownership of a glider are shown in its history,
  based on its "since" and "until" dates
- Next-inspection reminders in the glider list, based on the months and/or
  flight hours until the next inspection recorded with the latest official
  inspection, or with a professional inspection explicitly marked as counting
  toward it
- Glider details: serial number, size, color, certification class (EN, CCC,
  LTF), certified takeoff weight range and year of manufacture
- Prior flights and flight hours of a glider, e.g. by a previous owner, shown
  on the glider page together with the total including them
- Documents for the events in the maintenance history of a glider, e.g.
  inspection reports or invoices (PDF, PNG or JPEG, up to 8 MiB each, at most
  5 per event)
- Currency for the costs of gliders and maintenance events, with a default
  currency in the profile. Existing costs have no currency until you set it,
  individually or for all of them on the profile page.

### Changed

- The glider list shows current and former gliders (those with an "until"
  date) in separate tables
- Glider names include the size, e.g. "Advance Xi (23)", also in the CSV
  import and export. Gliders sharing a name get the serial number or the
  year acquired added, e.g. "Advance Xi (23, 2024)". The CSV import still
  accepts the names of older exports as long as they match only one glider.
- The serial number of a glider must be unique, instead of the
  combination of manufacturer and model
- A database migration sets negative glider costs, which older versions
  accepted, to 0

Migration notes for self-hosters with a customized Nginx config or reverse
proxy (nothing to do if you use the provided `nginx.conf` and
`docker-compose.yml`):

- To get the correct 404 status code for invalid pages, adopt the changes to
  `nginx.conf`. It now includes the generated `nginx-dynamic-routes.conf`,
  which serves the pages with parameters (e.g. `/flights/123/`). Mount it at
  `/etc/nginx/flugbuech/dynamic-routes.conf` (see `docker-compose.yml`), or
  change the `include` path. Without the file, Nginx won't start.
- Allow request bodies of at least 8 MiB, so that documents can be uploaded
  (Nginx only allows 1 MiB by default).

### Fixed

- Add side margins to the update notice on small screens
- Return the correct 404 status code when requesting an invalid page
- Show "not found" instead of an internal error for an invalid ID in the URL
- Fix an error in the flight form and the CSV import when clearing the
  selected file, e.g. by canceling the file dialog
- Round the launch and landing time of IGC files correctly. Some were one
  minute too early, and times right before midnight were missing.
- Store empty glider source and comment fields and empty flight comments
  as empty, instead of showing them as blank values
- Allow several gliders of the same manufacturer and model, e.g. in
  different sizes or when buying the same model again, and show an error
  instead of failing with a server error when editing a glider into a
  duplicate
- Keep the selected IGC file when dropping something other than a file, e.g.
  text or a link, onto the flight form
- Show an error and allow another attempt when deleting a glider, flight or
  location fails due to a network error. Disable the cancel button while the
  deletion is in progress.

## [1.2.0](https://github.com/dbrgn/flugbuech/tree/v1.2.0) - 2026-12-17

### Added

- Translations to Spanish, French, Italian and Esperanto
- Search the launch and landing sites in the flight form by typing parts of
  their name or their country code, instead of picking them from a long list

### Changed

- Replace the deprecated "chrono" library with "jiff"
- Link the glider on the flight detail page to the glider detail page

### Fixed

- Mention the CSV export in the FAQ on the start page, which still claimed
  that export isn't implemented yet
- Greet logged out users as a translated "Visitor" instead of an
  untranslated "Guest"
- Fix the flight list button layout on mobile: Wrap the buttons instead of
  stretching them, and use smaller CSV buttons with shorter labels

## [1.1.0](https://github.com/dbrgn/flugbuech/tree/v1.1.0) - 2026-12-16

### Added

- Fill in the country code and elevation of a location when setting its
  position on the map or entering its coordinates (elevation from swisstopo
  in Switzerland and Liechtenstein, from Mapbox elsewhere)
- Stats: Show the share of hike & fly flights as a percentage next to the
  hike & fly count in the yearly stats

### Changed

- Upgrade the map library MapLibre GL JS to version 6. Maps now require a
  browser with WebGL2 support.
- Backend: Replace the deprecated date/time library chrono with jiff
- Only accept flight dates between 1900 and 2100, in the flight form and in
  the CSV import
- A database migration moves flight and glider dates after the year 9999
  (only possible through typos), which can no longer be loaded, to the year
  9999. Times on the last day of 9999 are cleared.

### Fixed

- Show the correct map layers when switching the map type quickly
- Add the missing space in the message after updating a flight ("Flight42
  successfully updated")
- Show an error message instead of failing with an internal server error
  when adding or editing a flight with a flight number that is already in
  use
- Don't redirect to the login page and back when opening a page that
  requires a login (e.g. adding a flight) while logged in, which could
  discard input entered right after the page loaded

## [1.0.0](https://github.com/dbrgn/flugbuech/tree/v1.0.0) - 2026-12-10

This is the first tagged release of Flugbuech. The versions before 1.0.0
were assigned retroactively, based on the news section on the home page.
They were never tagged or released.

### Added

- Dark mode: Choose between a light theme, a dark theme or your system
  setting in the navigation bar
- Show the current version in the footer (including the commit hash for
  builds that are not releases)
- Detect new deployments and offer to reload the page
- Warn before leaving a form with unsaved changes
- Publish versioned Docker images (`dbrgn/flugbuech:<major>.<minor>.<patch>`
  and `dbrgn/flugbuech:<major>.<minor>`)

### Changed

- The Docker image tag `latest` now points to the latest release instead of
  the `main` branch. Use `dbrgn/flugbuech:main` to follow the `main` branch.
- Turn the language picker into a navbar dropdown
- Upgrade PostGIS minor versions on startup, use the PostGIS 17-3.7 image
- Cache the static build output with content hashes forever

### Fixed

- Fix IGC file handling in the flight form
- Always revalidate HTML pages, so that browsers don't keep loading an
  outdated version of the app

## [0.11.0] - 2026-12-06

### Added

- Log flights with a date but without launch or landing times (also in the
  CSV import and export)
- Mark yearly flight time in the stats as incomplete if flights lack times

### Changed

- Upgrade to SvelteKit 3
- Base flight stats and sorting on the launch date

### Fixed

- Accept whitespace around colons in CSV import
- Fall back to the home page if the post-login redirect target is not a
  route

### Security

- Reject protocol-relative URLs as post-login redirect targets

## [0.10.0] - 2026-12-03

### Added

- Export flights as CSV from the flight list

## [0.9.2] - 2025-11-14

### Changed

- Move domain from flugbuech.bargen.dev to flugbue.ch

## [0.9.1] - 2025-08-23

### Changed

- Improve flight and location table layout, especially on mobile devices
- Mention map providers in the privacy policy

### Fixed

- Fix success messages when adding or editing locations

## [0.9.0] - 2024-05-25

### Added

- German translation

## [0.8.0] - 2024-05-14

### Added

- Overview map of all visited locations in the location list

## [0.7.0] - 2024-04-01

### Added

- CSV import for flights

## [0.6.0] - 2024-03-19

### Added

- Opt-in newsletter, configurable in the user profile

## [0.5.0] - 2024-03-13

### Changed

- Rewrite the complete UI from scratch as a SvelteKit app, backed by a
  REST API

## [0.4.0] - 2023-12-21

### Added

- Privacy policy

## [0.3.0] - 2021-09-13

### Added

- User registration
- Deleting locations
- Swisstopo maps

## [0.2.0] - 2020-07-11

### Added

- Stats
- Editing gliders
- Deleting flights
- Password change

## [0.1.0] - 2019-12-18

### Added

- Initial version with simple IGC import
