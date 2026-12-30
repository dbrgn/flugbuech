use jiff::Timestamp;
use log::error;
use rocket::{get, http::ContentType};

use crate::{
    auth, data,
    models::Flight,
    responders::{ApiError, FileAttachment},
};

use super::{CsvRecord, NameTable, VALID_HEADERS};

// API endpoints

/// Export all of the user's flights as a CSV file.
///
/// The format mirrors the one accepted by [`process_csv`], so an exported file
/// can be re-imported.
#[get("/flights/export_csv")]
pub async fn export_csv(user: auth::AuthUser, database: data::Database) -> Result<FileAttachment, ApiError> {
    let user = user.into_inner();

    let csv_bytes = database
        .run(move |db| {
            let flights = data::get_flights_for_user(db, &user);
            let gliders = NameTable::for_gliders(db, &user);
            let locations = NameTable::for_locations(db, &user);
            flights_to_csv(flights, &gliders, &locations)
        })
        .await
        .map_err(|e| {
            error!("Failed to serialize flights to CSV: {e}");
            ApiError::IoError {
                message: "Failed to generate CSV".to_string(),
            }
        })?;

    // Date is safe for use in a filename without escaping (digits and hyphens only)
    let filename = format!("flights_{}.csv", Timestamp::now().strftime("%Y-%m-%d"));

    Ok(FileAttachment::new(
        csv_bytes,
        ContentType::new("text", "csv"),
        &filename,
    ))
}

// Rank 1 instead of the usual 2, to avoid colliding with `GET /flights/<id>` (rank 2)
#[get("/flights/export_csv", rank = 1)]
pub fn export_csv_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

// Helpers

/// Serialize the given flights into CSV bytes matching the import format.
///
/// Glider and location IDs are resolved to names via the provided name tables,
/// mirroring the matching done during import.
fn flights_to_csv(
    flights: Vec<Flight>,
    gliders: &NameTable,
    locations: &NameTable,
) -> ::csv::Result<Vec<u8>> {
    let lookup = |table: &NameTable, id: i32| table.name_for_id(id).map(str::to_owned);

    // Write the header row explicitly: The serializer would only write it along
    // with the first record, resulting in an empty file if there are no flights.
    let mut writer = ::csv::WriterBuilder::new()
        .has_headers(false)
        .delimiter(b',')
        .quote(b'"')
        .from_writer(Vec::new());
    writer.write_record(VALID_HEADERS)?;

    for flight in flights {
        let record = CsvRecord {
            number: flight.number,
            date: flight
                .launch_date
                .map(|date| date.strftime("%Y-%m-%d").to_string()),
            glider: flight.glider_id.and_then(|id| lookup(gliders, id)),
            launch_site: flight.launch_at.and_then(|id| lookup(locations, id)),
            launch_time_utc: flight.launch_time.map(|dt| dt.strftime("%H:%M:%S").to_string()),
            landing_site: flight.landing_at.and_then(|id| lookup(locations, id)),
            landing_time_utc: flight.landing_time.map(|dt| dt.strftime("%H:%M:%S").to_string()),
            track_distance: flight.track_distance,
            hikeandfly: Some(flight.hikeandfly),
            comment: flight.comment,
            xcontest_url: flight.xcontest_url,
            xcontest_tracktype: flight.xcontest_tracktype,
            xcontest_scored_distance: flight.xcontest_distance,
            video_url: flight.video_url,
        };
        writer.serialize(record)?;
    }

    writer
        .into_inner()
        .map_err(|err| ::csv::Error::from(err.into_error()))
}

#[cfg(test)]
mod tests {
    use jiff::civil;
    use rocket::{http::Status, local::blocking::Client};

    use crate::{
        csv::import::{analyze_csv, ApiCsvFlightPreview, Message},
        flights,
        models::{NewFlight, NewGlider, NewLocation},
        test_utils::{make_test_config, utc_datetime, DbTestContext},
    };

    use super::*;

    /// Create a new test client with the CSV and flight routes mounted (like in
    /// production, where they share the `/flights` prefix). Cookie tracking is disabled.
    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", crate::csv::api_routes())
            .mount("/", flights::api_routes());
        Client::untracked(app).expect("valid rocket instance")
    }

    fn empty_vec() -> Vec<Message> {
        vec![]
    }

    #[test]
    fn export_csv_requires_login() {
        let client = make_client();

        let response = client.get("/flights/export_csv").dispatch();

        assert_eq!(response.status(), Status::Unauthorized);
        assert!(response.into_string().unwrap().contains("MissingAuthentication"));
    }

    #[test]
    fn export_csv_logged_in() {
        let ctx = DbTestContext::new();
        let client = make_client();
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                number: Some(1),
                ..Default::default()
            },
            None,
        )
        .unwrap();

        let response = client
            .get("/flights/export_csv")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();

        assert_eq!(response.status(), Status::Ok);
        assert_eq!(response.content_type(), Some(ContentType::new("text", "csv")));
        assert!(response.into_string().unwrap().starts_with("number,date,glider,"));
    }

    /// The explicitly written header row must match the order of the `CsvRecord`
    /// fields, otherwise values would end up in the wrong columns.
    #[test]
    fn valid_headers_match_csv_record_fields() {
        let mut writer = ::csv::Writer::from_writer(Vec::new());
        writer
            .serialize(CsvRecord {
                number: None,
                date: None,
                glider: None,
                launch_site: None,
                launch_time_utc: None,
                landing_site: None,
                landing_time_utc: None,
                track_distance: None,
                hikeandfly: None,
                comment: None,
                xcontest_url: None,
                xcontest_tracktype: None,
                xcontest_scored_distance: None,
                video_url: None,
            })
            .unwrap();
        let csv = String::from_utf8(writer.into_inner().unwrap()).unwrap();
        let serde_header = csv.lines().next().unwrap();

        assert_eq!(serde_header, VALID_HEADERS.join(","));
    }

    #[test]
    fn export_csv_without_flights_contains_header() {
        let csv_bytes = flights_to_csv(vec![], &NameTable(vec![]), &NameTable(vec![])).unwrap();

        assert_eq!(
            String::from_utf8(csv_bytes).unwrap(),
            format!("{}\n", VALID_HEADERS.join(","))
        );
    }

    /// Export a user's flights, then re-import the resulting CSV into a *different*
    /// account that has the same gliders/locations (the real restore use case).
    /// The flights must round-trip without warnings or errors.
    #[test]
    fn export_csv_round_trip() {
        let ctx = DbTestContext::new();

        // Source account (testuser1): gliders, locations and flights to export
        let glider1 = data::create_glider(
            &mut ctx.force_get_conn(),
            NewGlider {
                user_id: ctx.testuser1.user.id,
                manufacturer: "Advance".into(),
                model: "Alpha".into(),
                since: None,
                until: None,
                source: None,
                cost: None,
                cost_currency: None,
                comment: None,
                ..Default::default()
            },
        )
        .unwrap();
        let züri1 = data::create_location(
            &mut ctx.force_get_conn(),
            NewLocation {
                name: "Züri".into(),
                country: "CH".into(),
                elevation: 0,
                user_id: ctx.testuser1.user.id,
                geog: None,
            },
        );
        let rappi1 = data::create_location(
            &mut ctx.force_get_conn(),
            NewLocation {
                name: "Rappi".into(),
                country: "CH".into(),
                elevation: 0,
                user_id: ctx.testuser1.user.id,
                geog: None,
            },
        );
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                number: Some(1),
                glider_id: Some(glider1.id),
                launch_at: Some(züri1.id),
                landing_at: Some(rappi1.id),
                launch_date: Some(civil::date(2020, 1, 1)),
                launch_time: Some(utc_datetime(2020, 1, 1, 10, 0, 0)),
                landing_time: Some(utc_datetime(2020, 1, 1, 11, 0, 0)),
                track_distance: Some(44.7),
                xcontest_tracktype: Some("free_flight".into()),
                xcontest_distance: Some(27.0),
                xcontest_url: Some("https://xcontest.org/myflight/".into()),
                comment: Some("Some flying, some scratching".into()),
                video_url: Some("https://youtube.com/myvid".into()),
                hikeandfly: false,
            },
            None,
        )
        .unwrap();
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                number: Some(2),
                glider_id: Some(glider1.id),
                launch_at: Some(rappi1.id),
                landing_at: Some(züri1.id),
                launch_date: Some(civil::date(2020, 1, 2)),
                launch_time: Some(utc_datetime(2020, 1, 2, 12, 1, 2)),
                landing_time: Some(utc_datetime(2020, 1, 2, 14, 50, 50)),
                track_distance: Some(50.0),
                comment: Some("Way back".into()),
                hikeandfly: true,
                ..Default::default()
            },
            None,
        )
        .unwrap();

        // Target account (testuser2): same gliders/locations by name, no flights yet
        let glider2 = data::create_glider(
            &mut ctx.force_get_conn(),
            NewGlider {
                user_id: ctx.testuser2.user.id,
                manufacturer: "Advance".into(),
                model: "Alpha".into(),
                since: None,
                until: None,
                source: None,
                cost: None,
                cost_currency: None,
                comment: None,
                ..Default::default()
            },
        )
        .unwrap();
        let züri2 = data::create_location(
            &mut ctx.force_get_conn(),
            NewLocation {
                name: "Züri".into(),
                country: "CH".into(),
                elevation: 0,
                user_id: ctx.testuser2.user.id,
                geog: None,
            },
        );
        let rappi2 = data::create_location(
            &mut ctx.force_get_conn(),
            NewLocation {
                name: "Rappi".into(),
                country: "CH".into(),
                elevation: 0,
                user_id: ctx.testuser2.user.id,
                geog: None,
            },
        );

        // Export testuser1's flights
        let flights = data::get_flights_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let gliders = NameTable::for_gliders(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let locations = NameTable::for_locations(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let csv_bytes = flights_to_csv(flights, &gliders, &locations).unwrap();

        // Re-import into testuser2
        let result = analyze_csv(csv_bytes, &ctx.testuser2.user, &mut ctx.force_get_conn());

        assert_eq!(result.warnings, empty_vec());
        assert_eq!(result.errors, empty_vec());

        // Flights are ordered by number descending, so #2 comes first
        assert_eq!(
            result.flights[0],
            ApiCsvFlightPreview {
                csv_row: 1,
                number: Some(2),
                glider_id: Some(glider2.id),
                launch_at: Some(rappi2.id),
                landing_at: Some(züri2.id),
                launch_date: Some(civil::date(2020, 1, 2)),
                launch_time: Some(utc_datetime(2020, 1, 2, 12, 1, 2)),
                landing_time: Some(utc_datetime(2020, 1, 2, 14, 50, 50)),
                track_distance: Some(50.0),
                comment: Some("Way back".into()),
                hikeandfly: true,
                ..Default::default()
            }
        );
        assert_eq!(
            result.flights[1],
            ApiCsvFlightPreview {
                csv_row: 2,
                number: Some(1),
                glider_id: Some(glider2.id),
                launch_at: Some(züri2.id),
                landing_at: Some(rappi2.id),
                launch_date: Some(civil::date(2020, 1, 1)),
                launch_time: Some(utc_datetime(2020, 1, 1, 10, 0, 0)),
                landing_time: Some(utc_datetime(2020, 1, 1, 11, 0, 0)),
                track_distance: Some(44.7),
                xcontest_tracktype: Some("free_flight".into()),
                xcontest_distance: Some(27.0),
                xcontest_url: Some("https://xcontest.org/myflight/".into()),
                comment: Some("Some flying, some scratching".into()),
                video_url: Some("https://youtube.com/myvid".into()),
                hikeandfly: false,
            }
        );
    }

    /// Export the flights of test user 1 as CSV text.
    fn export_user1(ctx: &DbTestContext) -> String {
        let client = make_client();
        let response = client
            .get("/flights/export_csv")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(response.status(), Status::Ok);
        response.into_string().unwrap()
    }

    #[test]
    fn export_csv_date_only() {
        let ctx = DbTestContext::new();
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                number: Some(1),
                launch_date: Some(civil::date(2020, 1, 2)),
                ..Default::default()
            },
            None,
        )
        .unwrap();

        let csv = export_user1(&ctx);
        let row: Vec<&str> = csv.lines().nth(1).unwrap().split(',').collect();
        let column = |name: &str| row[VALID_HEADERS.iter().position(|h| *h == name).unwrap()];
        assert_eq!(column("date"), "2020-01-02");
        assert_eq!(column("launch_time_utc"), "");
        assert_eq!(column("landing_time_utc"), "");
    }

    /// A flight crossing midnight (UTC) is exported with times only, and must
    /// be restored with the landing on the next day.
    #[test]
    fn export_csv_midnight_round_trip() {
        let ctx = DbTestContext::new();
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                number: Some(1),
                launch_date: Some(civil::date(2020, 1, 2)),
                launch_time: Some(utc_datetime(2020, 1, 2, 23, 30, 0)),
                landing_time: Some(utc_datetime(2020, 1, 3, 0, 15, 0)),
                ..Default::default()
            },
            None,
        )
        .unwrap();

        let csv = export_user1(&ctx);
        let result = analyze_csv(csv.into_bytes(), &ctx.testuser2.user, &mut ctx.force_get_conn());
        assert_eq!(result.warnings, empty_vec());
        assert_eq!(result.errors, empty_vec());
        assert_eq!(result.flights[0].launch_date, Some(civil::date(2020, 1, 2)));
        assert_eq!(
            result.flights[0].launch_time,
            Some(utc_datetime(2020, 1, 2, 23, 30, 0))
        );
        assert_eq!(
            result.flights[0].landing_time,
            Some(utc_datetime(2020, 1, 3, 0, 15, 0))
        );
    }
}
