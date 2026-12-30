# Flugbuech

[![Build status: Backend](https://github.com/dbrgn/flugbuech/actions/workflows/backend.yml/badge.svg)](https://github.com/dbrgn/flugbuech/actions/workflows/backend.yml)
[![Build status: Frontend](https://github.com/dbrgn/flugbuech/actions/workflows/frontend.yml/badge.svg)](https://github.com/dbrgn/flugbuech/actions/workflows/frontend.yml)
[![Docker image](https://img.shields.io/badge/docker%20image-dbrgn%2Fflugbuech-blue)](https://hub.docker.com/r/dbrgn/flugbuech/)

Personal flight log for paragliding pilots. Written with
[Rust](https://www.rust-lang.org/) / [Rocket](https://rocket.rs/) in
the backend and Bulma CSS / SvelteKit in the frontend.

![Screenshot](screenshot.png)

This software is mostly aimed at pilots that track their flights using a GPS
tracker which generates IGC files, but it can also be used without an IGC file
for every flight.

The IGC file is stored together with the flight data. Every flight can be
linked to an [XContest](https://www.xcontest.org/) upload.

A free hosted version of the flight book can be found at
[flugbue.ch](https://flugbue.ch/). Registration is open!

If you have any question, you can contact me at
[flugbuech@bargen.dev](mailto:flugbuech@bargen.dev).

## Status

### Features

- Add flights manually to the database
- Add flights through IGC file upload (all relevant flight data like launch
  time/location, landing time/location, duration, distance, etc can be
  extracted from that file)
- Add/edit/delete launch/landing locations
- Map of all locations
- Add/edit/delete gliders/wings
- Glider pages with a maintenance history: official, professional and
  self-inspections, repairs, incidents like tree landings (optionally linked
  to the flight during which they happened) and other events
- Reminders for the next inspection, after a number of months and/or flight
  hours since the last inspection (whichever comes first)
- Stats about the past flights
- Import flights from CSV
- Import flights from XContest with a bookmarklet
- Translation support: English, German, Spanish, French, Italian and
  Esperanto

See <https://flugbue.ch/screenshots/> for a good overview.

### What's not yet implemented

- [ ] Password recovery
- [ ] Showing flight track on a map
- [ ] Map with all your flights
- [ ] Make it easier to self-host
- [ ] Import launch / landing locations from a public database
- [ ] Direct upload to XContest

## Setup

Requirements:

- Rust stable (see `rust-toolchain` file)
- PostgreSQL + PostGIS
- For building the frontend components: nodejs / npm
- For production environments: A reverse proxy like Nginx

Install `diesel_cli`:

    cargo install -f --locked diesel_cli --no-default-features --features postgres

Start PostGIS database:

    docker run -d --name flugbuech-pg \
      -e POSTGRES_DB=flugbuech \
      -e POSTGRES_USER=flugbuech \
      -e POSTGRES_PASSWORD=flugbuech-dev-password \
      -p 127.0.0.1:5432:5432 \
      docker.io/postgis/postgis:17-3.7

Prepare database and run migrations:

    diesel setup

(Note: You can also apply migrations by starting with the `--migrate` flag)

Install frontend dependencies:

    (cd frontend && npm install)

You're set up! To start the development API server:

    cargo run

To create a `demo` user (password `demo`) with realistic test data
(gliders with their maintenance history, locations and 350 flights), run:

    cargo run --bin seed

The demo user is deleted and recreated on every run. The seed refuses to run
against non-local databases.

And to run the development frontend server in a second terminal window:

    cd frontend && npm run dev

Then go to <http://localhost:5173/> to view the local application.

## Creating test users

Head to <http://localhost:5173/auth/registration> and sign up regularly.

## Testing

First, set up a test database:

    docker exec flugbuech-pg createdb -U flugbuech flugbuech_test

Run backend tests:

    cargo test

To run frontend tests:

    cd frontend
    npm run test

## Resetting Password

To reset a password directly in the database:

    UPDATE users
    SET password = crypt('newpassword', gen_salt('bf', 10))
    WHERE username = 'user';

## Deployment

If you want to deploy this software using Docker, please take a look at the
provided `docker-compose.yml` file. It can serve as an example on how to host
Flugbuech. The image is also available [on Docker
Hub](https://hub.docker.com/r/dbrgn/flugbuech/), images are re-built at least
weekly. See [Docker image tags](#docker-image-tags) for the available tags.

**IMPORTANT**: Make sure to change the `ROCKET_SECRET_KEY` variable when
configuring your deployment!

## Versioning and Releases

Flugbuech uses a single [semantic version](https://semver.org/) for both the
backend and the frontend. It is defined in `Cargo.toml` and
`frontend/package.json` (and their lockfiles), which must always be in sync.
`scripts/check-version.sh` verifies this in CI. The steps to publish a release
are listed in `RELEASING.md`.

- **Major**: Breaking changes for people hosting Flugbuech (e.g. changed
  configuration, manual migration steps, removed API endpoints)
- **Minor**: New features
- **Patch**: Bug fixes only

The version is shown in the footer. Builds from `main` additionally show the
commit as [build metadata](https://semver.org/#spec-item-10), e.g.
`v1.0.0+a345d3c`. The commit is passed to the Docker build as `GIT_COMMIT`
build argument.

Pushing a `vX.Y.Z` tag triggers the release workflow. It verifies the version,
runs the tests, pushes the Docker images and creates a GitHub release.

### Changelog

Add all changes to the `[Unreleased]` section of `CHANGELOG.md`, in the same
pull request as the change itself. Significant user-facing changes additionally
get an entry in the news section of the start page.

The changelog section of a release becomes the description of its GitHub
release.

### Docker image tags

| Tag      | Updated on                       |
| -------- | -------------------------------- |
| `X.Y.Z`  | Release of exactly that version  |
| `X.Y`    | Every release in that minor line |
| `latest` | Every release                    |
| `main`   | Every push to `main`             |

`latest` points to the most recently published release. When releasing a patch
for an older minor line (e.g. `1.0.1` after `1.1.0`), it moves back to that
older version. In that case, re-run the Docker job of the newest release
afterwards.

## License

Licensed under the AGPL version 3 or later. See `LICENSE.md` file.

    Copyright (C) 2019–2026 Danilo Bargen

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU Affero General Public License as
    published by the Free Software Foundation, either version 3 of the
    License, or (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU Affero General Public License for more details.

    You should have received a copy of the GNU Affero General Public License
    along with this program.  If not, see <https://www.gnu.org/licenses/>.

## Credits

- Background photo by [eberhard grossgasteiger on Unsplash](https://unsplash.com/photos/15KSFB1n0FU)
