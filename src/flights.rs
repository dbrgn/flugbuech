//! Flight views.

use std::{collections::HashMap, io::Cursor, sync::Arc};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use diesel::result::{DatabaseErrorKind, Error as DieselError, QueryResult};
use jiff::{civil, Timestamp};
use rocket::{
    delete, get,
    http::{ContentType, Header, Status},
    post,
    request::Request,
    response::{self, Responder, Response},
    routes,
    serde::json::Json,
    Route,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth, data,
    models::{Location, NewFlight, User},
    normalize_optional_text,
    responders::ApiError,
    utc_timestamp,
};

// API types

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiFlightLocation {
    id: i32,
    name: String,
    country_code: String,
    elevation: i32,
}

impl From<Location> for ApiFlightLocation {
    fn from(location: Location) -> Self {
        ApiFlightLocation {
            id: location.id,
            name: location.name,
            country_code: location.country,
            elevation: location.elevation,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiFlightListItem {
    /// Flight ID
    id: i32,
    /// The user-defined flight number
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<i32>,
    /// The name of the glider used
    #[serde(skip_serializing_if = "Option::is_none")]
    glider_name: Option<String>,
    /// Inlined launch location
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_at: Option<i32>,
    /// Inlined landing location
    #[serde(skip_serializing_if = "Option::is_none")]
    landing_at: Option<i32>,
    /// Date of launch (UTC)
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_date: Option<civil::Date>,
    /// Time of launch
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_time: Option<Timestamp>,
    /// Time of landing
    #[serde(skip_serializing_if = "Option::is_none")]
    landing_time: Option<Timestamp>,
    /// Flight duration in seconds
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<u64>,
    /// GPS track length
    #[serde(skip_serializing_if = "Option::is_none")]
    track_distance: Option<f32>,
    /// XContest tracktype (free_flight, flat_triangle or fai_triangle)
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_tracktype: Option<String>,
    /// XContest distance
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_distance: Option<f32>,
    /// XContest URL
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_url: Option<String>,
    /// Comment your flight
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    /// Link to a video of your flight
    #[serde(skip_serializing_if = "Option::is_none")]
    video_url: Option<String>,
    /// Whether you hiked up to launch
    hikeandfly: bool,
    /// Whether an IGC file is present for this flight
    has_igc: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiFlights {
    flights: Vec<ApiFlightListItem>,
    locations: HashMap<i32, ApiFlightLocation>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiFlight {
    /// Flight ID
    id: i32,
    /// The user-defined flight number
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<i32>,
    /// The glider used
    #[serde(skip_serializing_if = "Option::is_none")]
    glider_name: Option<String>,
    /// The ID of the glider used
    #[serde(skip_serializing_if = "Option::is_none")]
    glider_id: Option<i32>,
    /// Launch location
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_at: Option<ApiFlightLocation>,
    /// Landing location
    #[serde(skip_serializing_if = "Option::is_none")]
    landing_at: Option<ApiFlightLocation>,
    /// Date of launch (UTC)
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_date: Option<civil::Date>,
    /// Time of launch
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_time: Option<Timestamp>,
    /// Time of landing
    #[serde(skip_serializing_if = "Option::is_none")]
    landing_time: Option<Timestamp>,
    /// Flight duration in seconds
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<u64>,
    /// GPS track length
    #[serde(skip_serializing_if = "Option::is_none")]
    track_distance: Option<f32>,
    /// XContest tracktype (free_flight, flat_triangle or fai_triangle)
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_tracktype: Option<String>,
    /// XContest distance
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_distance: Option<f32>,
    /// XContest URL
    #[serde(skip_serializing_if = "Option::is_none")]
    xcontest_url: Option<String>,
    /// Comment your flight
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    /// Link to a video of your flight
    #[serde(skip_serializing_if = "Option::is_none")]
    video_url: Option<String>,
    /// Whether you hiked up to launch
    hikeandfly: bool,
    /// Whether an IGC file is present for this flight
    has_igc: bool,
}

// Date and time handling

/// Earliest accepted launch date of a flight.
pub(crate) const MIN_LAUNCH_DATE: civil::Date = civil::date(1900, 1, 1);

/// Latest accepted launch date of a flight.
pub(crate) const MAX_LAUNCH_DATE: civil::Date = civil::date(2100, 12, 31);

/// Validate that a launch date is plausible.
///
/// This rejects typos (e.g. year 2205) and keeps the launch and landing
/// timestamps within the range supported by [`Timestamp`].
pub(crate) fn validate_launch_date(date: civil::Date) -> Result<(), String> {
    if !(MIN_LAUNCH_DATE..=MAX_LAUNCH_DATE).contains(&date) {
        return Err(format!(
            "Launch date {date} must be between {MIN_LAUNCH_DATE} and {MAX_LAUNCH_DATE}"
        ));
    }
    Ok(())
}

/// Combine a UTC date and optional UTC times into launch and landing timestamps.
///
/// If both times are given and the landing time is earlier than the launch
/// time, the landing is on the next day. Without a launch time, the landing
/// is always on the given date.
pub(crate) fn combine_date_and_times(
    date: civil::Date,
    launch: Option<civil::Time>,
    landing: Option<civil::Time>,
) -> (Option<Timestamp>, Option<Timestamp>) {
    let launch_time = launch.map(|time| utc_timestamp(date.to_datetime(time)));
    let landing_time = landing.map(|time| {
        let crosses_midnight = launch.is_some_and(|launch| time < launch);
        let landing_date = if crosses_midnight {
            date.tomorrow().expect("date out of range")
        } else {
            date
        };
        utc_timestamp(landing_date.to_datetime(time))
    });
    (launch_time, landing_time)
}

// Forms

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FlightAddUpdateForm {
    /// Flight number
    number: Option<i32>,
    /// Glider ID
    glider: Option<i32>,
    /// Launch site ID
    launch_site: Option<i32>,
    /// Landing site ID
    landing_site: Option<i32>,
    /// Launch date
    launch_date: Option<civil::Date>,
    /// Launch time
    launch_time: Option<civil::Time>,
    /// Landing time
    landing_time: Option<civil::Time>,
    /// Whether this was a hikeandfly tour
    hikeandfly: Option<bool>,
    /// Track distance in km
    track_distance: Option<f32>,
    /// XContest tracktype
    xcontest_tracktype: Option<String>,
    /// XContest distance in km
    xcontest_distance: Option<f32>,
    /// XContest URL
    xcontest_url: Option<String>,
    /// Flight comment
    comment: Option<String>,
    /// Flight video URL
    video_url: Option<String>,
    /// IGC file bytes as URL-safe base64 string
    igc_data: Option<String>,
}

// API endpoints

#[get("/flights")]
pub async fn list(database: data::Database, user: auth::AuthUser) -> Json<ApiFlights> {
    let user = Arc::new(user.into_inner());

    // Get all flights for user
    let flights = database
        .run({
            let user = user.clone();
            move |db| data::get_flights_for_user(db, &user)
        })
        .await;

    // Get all gliders for user
    let glider_name_map = database
        .run({
            let user = user.clone();
            move |db| data::get_gliders_for_user(db, &user)
        })
        .await
        .into_iter()
        .map(|glider| (glider.id, glider.to_string()))
        .collect::<HashMap<i32, String>>();

    // Get all locations used
    let mut location_ids = flights
        .iter()
        .flat_map(|flight| vec![flight.launch_at, flight.landing_at])
        .flatten()
        .collect::<Vec<_>>();
    location_ids.sort_unstable();
    location_ids.dedup();
    let location_map = database
        .run(move |db| data::get_locations_with_ids(db, &location_ids))
        .await
        .into_iter()
        .map(|location| (location.id, location.into()))
        .collect::<HashMap<i32, ApiFlightLocation>>();

    // Get all flight IDs with IGC files
    let flight_ids_with_igc = database
        .run({
            let user = user.clone();
            move |db| data::get_flight_ids_with_igc_for_user(db, &user)
        })
        .await;

    // Add details to flights
    let api_flights = flights
        .into_iter()
        .map(|flight| {
            // Look up glider name
            let glider_name = flight.glider_id.and_then(|id| glider_name_map.get(&id).cloned());

            // Calculate duration
            let duration_seconds = match (flight.launch_time, flight.landing_time) {
                (Some(launch), Some(landing)) => {
                    let duration = launch.duration_until(landing).as_secs();
                    if duration < 0 {
                        None
                    } else {
                        Some(duration as u64)
                    }
                }
                _ => None,
            };

            // Look up whether an IGC file exists for this flight
            let has_igc = flight_ids_with_igc.contains(&flight.id);

            ApiFlightListItem {
                id: flight.id,
                number: flight.number,
                glider_name,
                launch_at: flight.launch_at,
                landing_at: flight.landing_at,
                launch_date: flight.launch_date,
                launch_time: flight.launch_time,
                landing_time: flight.landing_time,
                duration_seconds,
                track_distance: flight.track_distance,
                xcontest_tracktype: flight.xcontest_tracktype,
                xcontest_distance: flight.xcontest_distance,
                xcontest_url: flight.xcontest_url,
                comment: flight.comment,
                video_url: flight.video_url,
                hikeandfly: flight.hikeandfly,
                has_igc,
            }
        })
        .collect::<Vec<_>>();

    // Render template
    Json(ApiFlights {
        locations: location_map,
        flights: api_flights,
    })
}

#[get("/flights", rank = 2)]
pub fn list_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

#[get("/flights/<id>")]
pub async fn get(id: i32, database: data::Database, user: auth::AuthUser) -> Result<Json<ApiFlight>, Status> {
    let user = user.into_inner();

    // Get flight
    let flight = match database.run(move |db| data::get_flight_with_id(db, id)).await {
        Some(flight) => Arc::new(flight),
        None => return Err(Status::NotFound),
    };

    // Ownership check
    if flight.user_id != user.id {
        return Err(Status::Forbidden);
    }

    // Check whether flight has IGC data
    let has_igc = database
        .run({
            let flight = flight.clone();
            move |db| data::flight_has_igc(db, &flight)
        })
        .await;

    // Resolve foreign keys
    let launch_at = database
        .run({
            let flight = flight.clone();
            move |db| flight.launch_at.and_then(|id| data::get_location_by_id(db, id))
        })
        .await
        .map(|location| location.into());
    let landing_at = database
        .run({
            let flight = flight.clone();
            move |db| flight.landing_at.and_then(|id| data::get_location_by_id(db, id))
        })
        .await
        .map(|location| location.into());
    let glider_name = database
        .run({
            let flight = flight.clone();
            move |db| flight.glider_id.and_then(|id| data::get_glider_by_id(db, id))
        })
        .await
        .map(|glider| glider.to_string());

    // Calculate duration
    let duration_seconds = match (flight.launch_time, flight.landing_time) {
        (Some(launch), Some(landing)) => {
            let duration = launch.duration_until(landing).as_secs();
            if duration < 0 {
                None
            } else {
                Some(duration as u64)
            }
        }
        _ => None,
    };

    // Render template
    let flight = Arc::try_unwrap(flight).expect("cannot unwrap flight Arc");
    Ok(Json(ApiFlight {
        id: flight.id,
        number: flight.number,
        glider_name,
        glider_id: flight.glider_id,
        launch_at,
        landing_at,
        launch_date: flight.launch_date,
        launch_time: flight.launch_time,
        landing_time: flight.landing_time,
        duration_seconds,
        track_distance: flight.track_distance,
        xcontest_tracktype: flight.xcontest_tracktype,
        xcontest_distance: flight.xcontest_distance,
        xcontest_url: flight.xcontest_url,
        comment: flight.comment,
        video_url: flight.video_url,
        hikeandfly: flight.hikeandfly,
        has_igc,
    }))
}

#[get("/flights/<id>", rank = 2)]
#[allow(unused_variables)]
pub fn get_nologin(id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

impl FlightAddUpdateForm {
    /// Validate a `FlightAddForm` submission and convert it to a `NewFlight` model.
    ///
    /// If validation fails, return error message.
    async fn into_new_flight(self, user: &User, database: &data::Database) -> Result<NewFlight, String> {
        // Look up and validate glider
        if let Some(glider_id) = self.glider {
            match database
                .run(move |db| data::get_glider_by_id(db, glider_id))
                .await
            {
                Some(glider) => {
                    // Glider found, validate ownership
                    if glider.user_id != user.id {
                        return Err("Invalid glider".into());
                    }
                }
                None => return Err("Invalid glider".into()),
            }
        }

        // Look up and validate locations
        let user_location_ids = database
            .run({
                let user = user.clone();
                move |db| data::get_locations_for_user(db, &user)
            })
            .await
            .into_iter()
            .map(|location| location.id)
            .collect::<Vec<_>>();
        if let Some(ref location_id) = self.launch_site {
            if !user_location_ids.contains(location_id) {
                return Err("Invalid launch location".into());
            }
        }
        if let Some(ref location_id) = self.landing_site {
            if !user_location_ids.contains(location_id) {
                return Err("Invalid landing location".into());
            }
        }

        // Validate distances (must be valid and non-negative)
        if let Some(distance) = self.track_distance {
            if distance.is_infinite()
                || distance.is_subnormal()
                || distance.is_nan()
                || distance.is_sign_negative()
            {
                return Err(format!("Invalid GPS track distance: {}", distance));
            }
        }
        if let Some(distance) = self.xcontest_distance {
            if distance.is_infinite()
                || distance.is_subnormal()
                || distance.is_nan()
                || distance.is_sign_negative()
            {
                return Err(format!("Invalid XContest scored distance: {}", distance));
            }
        }

        // Validate and combine date and times
        let (launch_time, landing_time) = match self.launch_date {
            Some(date) => {
                validate_launch_date(date)?;
                combine_date_and_times(date, self.launch_time, self.landing_time)
            }
            None if self.launch_time.is_some() || self.landing_time.is_some() => {
                return Err("Launch or landing time requires a date".into());
            }
            None => (None, None),
        };

        // Create model
        Ok(NewFlight {
            number: self.number,
            user_id: user.id,
            glider_id: self.glider,
            launch_at: self.launch_site,
            landing_at: self.landing_site,
            launch_date: self.launch_date,
            launch_time,
            landing_time,
            hikeandfly: self.hikeandfly.unwrap_or_default(),
            track_distance: self.track_distance,
            xcontest_tracktype: normalize_optional_text(self.xcontest_tracktype),
            xcontest_distance: self.xcontest_distance,
            xcontest_url: normalize_optional_text(self.xcontest_url),
            comment: normalize_optional_text(self.comment),
            video_url: normalize_optional_text(self.video_url),
        })
    }
}

/// Map a database error that occurred while saving a flight to an API error.
fn flight_save_error(error: DieselError, number: Option<i32>) -> ApiError {
    // The only unique constraint on flights is the flight number per user
    if let DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, _) = error {
        let number = number.map(|n| format!(" {n}")).unwrap_or_default();
        return ApiError::Conflict {
            message: format!("Flight number{number} is already in use"),
        };
    }
    log::error!("Could not save flight: {error}");
    ApiError::InternalError
}

#[post("/flights", data = "<data>")]
pub async fn add(
    user: auth::AuthUser,
    database: data::Database,
    data: Json<FlightAddUpdateForm>,
) -> Result<Status, ApiError> {
    log::debug!("flights::add");
    let user = user.into_inner();

    // TODO: Test error handling for too-large IGC file

    // Decode IGC data
    let igc_bytes = if let Some(ref base64) = data.igc_data {
        Some(
            URL_SAFE_NO_PAD
                .decode(base64)
                .map_err(|e| ApiError::InvalidData {
                    message: format!("Invalid base64 data for IGC file: {}", e),
                })?,
        )
    } else {
        None
    };

    // Convert request data into `NewFlight`
    let new_flight = data
        .into_inner()
        .into_new_flight(&user, &database)
        .await
        .map_err(|e| ApiError::InvalidData {
            message: format!("Invalid flight data: {}", e),
        })?;

    // Insert flight into database
    let number = new_flight.number;
    database
        .run(move |db| -> QueryResult<()> {
            data::create_flight(db, &new_flight, igc_bytes)?;
            log::info!("Created flight for user {}", user.id);
            if let Some(glider_id) = new_flight.glider_id {
                data::update_user_last_glider(db, &user, glider_id);
            }
            Ok(())
        })
        .await
        .map_err(|e| flight_save_error(e, number))?;

    Ok(Status::Created)
}

#[post("/flights/add", rank = 2)]
pub fn add_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/flights/<id>", data = "<data>")]
pub async fn edit(
    user: auth::AuthUser,
    database: data::Database,
    id: i32,
    data: Json<FlightAddUpdateForm>,
) -> Result<Status, ApiError> {
    log::debug!("flights::add");
    let user = user.into_inner();

    // Decode IGC data
    let igc_bytes = if let Some(ref base64) = data.igc_data {
        Some(
            URL_SAFE_NO_PAD
                .decode(base64)
                .map_err(|e| ApiError::InvalidData {
                    message: format!("Invalid base64 data for IGC file: {}", e),
                })?,
        )
    } else {
        None
    };
    log::info!("flight igc {:?}", igc_bytes.is_some());

    // Get flight
    let mut flight = database
        .run(move |db| data::get_flight_with_id(db, id))
        .await
        .ok_or(ApiError::NotFound)?;

    // Ownership check
    if flight.user_id != user.id {
        return Err(ApiError::NotFound);
    }

    // TODO: Test error handling for too-large IGC file

    // Convert request data into `NewFlight`
    let new_flight = data
        .into_inner()
        .into_new_flight(&user, &database)
        .await
        .map_err(|e| ApiError::InvalidData {
            message: format!("Invalid flight data: {}", e),
        })?;

    // Update existing flight
    flight.number = new_flight.number;
    flight.glider_id = new_flight.glider_id;
    flight.launch_at = new_flight.launch_at;
    flight.landing_at = new_flight.landing_at;
    flight.launch_date = new_flight.launch_date;
    flight.launch_time = new_flight.launch_time;
    flight.landing_time = new_flight.landing_time;
    flight.hikeandfly = new_flight.hikeandfly;
    flight.track_distance = new_flight.track_distance;
    flight.xcontest_tracktype = new_flight.xcontest_tracktype;
    flight.xcontest_distance = new_flight.xcontest_distance;
    flight.xcontest_url = new_flight.xcontest_url;
    flight.comment = new_flight.comment;
    flight.video_url = new_flight.video_url;

    // Save changes
    let number = flight.number;
    database
        .run(move |db| -> QueryResult<()> {
            data::update_flight(db, &flight)?;
            // Note: Only add IGC data if flight doesn't have IGC data yet. Never modify IGC.
            let has_igc = data::flight_has_igc(db, &flight);
            if !has_igc {
                if let Some(data) = igc_bytes {
                    data::update_igc(db, &flight, &data);
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| flight_save_error(e, number))?;

    Ok(Status::NoContent)
}

#[post("/flights/<id>", rank = 3)]
#[allow(unused_variables)]
pub fn edit_nologin(id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Delete a flight.
///
/// - Return "HTTP 204 No Content" if flight was deleted.
/// - Return "HTTP 404 Not Found" if flight was not found.
/// - Return "HTTP 403 Forbidden" if flight does not belong to user.
#[delete("/flights/<id>")]
pub async fn delete(user: auth::AuthUser, database: data::Database, id: i32) -> Result<Status, Status> {
    let user = user.into_inner();

    // Get data
    let flight = match database.run(move |db| data::get_flight_with_id(db, id)).await {
        Some(flight) => flight,
        None => return Err(Status::NotFound),
    };

    // Ownership check
    if flight.user_id != user.id {
        return Err(Status::Forbidden);
    }

    // Delete database entry
    let flight_id = flight.id;
    database
        .run(move |db| data::delete_flight(db, flight))
        .await
        .map(|()| {
            log::info!("Deleted flight with ID {}", flight_id);
            Status::NoContent
        })
        .map_err(|e| {
            log::error!("Could not delete flight with ID {}: {}", flight_id, e);
            Status::InternalServerError
        })
}

#[delete("/flights/<id>", rank = 2)]
#[allow(unused_variables)]
pub fn delete_nologin(id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

// IGC Download

/// Responder that returns the `data` bytes with the `content_type` header as a
/// file download (disposition=attachment).
pub struct FileAttachment {
    data: Vec<u8>,
    content_type: ContentType,
    filename: String,
}

impl FileAttachment {
    /// Note: Ensure that the `filename` does not need any escaping / encoding!
    ///       There will be no encoding done by this function.
    pub fn new(data: Vec<u8>, content_type: ContentType, filename: String) -> Self {
        Self {
            data,
            content_type,
            filename,
        }
    }
}

#[rocket::async_trait]
impl<'r> Responder<'r, 'static> for FileAttachment {
    fn respond_to(self, _: &'r Request<'_>) -> response::Result<'static> {
        Response::build()
            .header(self.content_type)
            .header(Header::new(
                "content-disposition",
                format!("attachment; filename=\"{}\"", self.filename),
            ))
            .sized_body(self.data.len(), Cursor::new(self.data))
            .ok()
    }
}

#[get("/flights/<id>/igc")]
pub async fn igc_download(
    user: auth::AuthUser,
    database: data::Database,
    id: i32,
) -> Result<FileAttachment, Status> {
    let user = user.into_inner();

    // Get flight
    let flight = match database.run(move |db| data::get_flight_with_id(db, id)).await {
        Some(flight) => flight,
        None => return Err(Status::NotFound),
    };

    // Ownership check
    if flight.user_id != user.id {
        return Err(Status::Forbidden);
    }

    // Get IGC data
    let flight_id = flight.id;
    match database
        .run(move |db| data::get_igc_for_flight(db, &flight))
        .await
    {
        Some(igc) => Ok(FileAttachment::new(
            igc.data,
            ContentType::new("application", "octet-stream"),
            format!("flight{}.igc", flight_id),
        )),
        None => Err(Status::NotFound),
    }
}

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![
        list,
        list_nologin,
        get,
        get_nologin,
        add,
        add_nologin,
        edit,
        edit_nologin,
        delete,
        delete_nologin,
        igc_download,
    ]
}

// TODO: API tests for flight submission and editing

#[cfg(test)]
mod tests {
    use diesel::prelude::*;
    use rocket::{self, local::blocking::Client};

    use crate::{
        models::NewFlight,
        schema::flights,
        test_utils::{make_test_config, utc_datetime, DbTestContext},
    };

    use super::*;

    mod date_time_combination {
        use super::*;

        fn date() -> civil::Date {
            civil::date(2024, 5, 1)
        }

        fn time(hour: i8, min: i8) -> civil::Time {
            civil::time(hour, min, 0, 0)
        }

        #[test]
        fn no_times() {
            assert_eq!(combine_date_and_times(date(), None, None), (None, None));
        }

        #[test]
        fn launch_only() {
            assert_eq!(
                combine_date_and_times(date(), Some(time(10, 0)), None),
                (Some(utc_datetime(2024, 5, 1, 10, 0, 0)), None)
            );
        }

        #[test]
        fn landing_only_same_day() {
            assert_eq!(
                combine_date_and_times(date(), None, Some(time(0, 30))),
                (None, Some(utc_datetime(2024, 5, 1, 0, 30, 0)))
            );
        }

        #[test]
        fn both_same_day() {
            assert_eq!(
                combine_date_and_times(date(), Some(time(10, 0)), Some(time(11, 0))),
                (
                    Some(utc_datetime(2024, 5, 1, 10, 0, 0)),
                    Some(utc_datetime(2024, 5, 1, 11, 0, 0))
                )
            );
        }

        #[test]
        fn both_midnight_crossing() {
            assert_eq!(
                combine_date_and_times(date(), Some(time(23, 30)), Some(time(0, 15))),
                (
                    Some(utc_datetime(2024, 5, 1, 23, 30, 0)),
                    Some(utc_datetime(2024, 5, 2, 0, 15, 0))
                )
            );
        }

        #[test]
        fn both_equal() {
            assert_eq!(
                combine_date_and_times(date(), Some(time(10, 0)), Some(time(10, 0))),
                (
                    Some(utc_datetime(2024, 5, 1, 10, 0, 0)),
                    Some(utc_datetime(2024, 5, 1, 10, 0, 0))
                )
            );
        }
    }

    /// The form sends times as "hh:mm" (time input) or "hh:mm:ss".
    #[test]
    fn form_parses_times_with_and_without_seconds() {
        let form: FlightAddUpdateForm = rocket::serde::json::serde_json::from_str(
            r#"{"launchDate":"2024-05-01","launchTime":"10:05","landingTime":"11:30:15"}"#,
        )
        .unwrap();
        assert_eq!(form.launch_date, Some(civil::date(2024, 5, 1)));
        assert_eq!(form.launch_time, Some(civil::time(10, 5, 0, 0)));
        assert_eq!(form.landing_time, Some(civil::time(11, 30, 15, 0)));
    }

    /// Create a new test client. Cookie tracking is disabled.
    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", api_routes());
        Client::untracked(app).expect("valid rocket instance")
    }

    /// Return the single flight of test user 1.
    fn only_flight_of_user1(ctx: &DbTestContext) -> crate::models::Flight {
        let flights = data::get_flights_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(flights.len(), 1);
        flights.into_iter().next().unwrap()
    }

    #[test]
    fn add_flight_date_combinations() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let post = |body: &str| {
            client
                .post("/flights")
                .header(ContentType::JSON)
                .body(body)
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch()
                .status()
        };
        let date = Some(civil::date(2024, 5, 1));

        // Date only
        assert_eq!(post(r#"{"launchDate":"2024-05-01"}"#), Status::Created);
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.launch_date, date);
        assert_eq!(flight.launch_time, None);
        assert_eq!(flight.landing_time, None);
        data::delete_flight(&mut ctx.force_get_conn(), flight).unwrap();

        // Date and launch time
        assert_eq!(
            post(r#"{"launchDate":"2024-05-01","launchTime":"10:00:00"}"#),
            Status::Created
        );
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.launch_date, date);
        assert_eq!(flight.launch_time, Some(utc_datetime(2024, 5, 1, 10, 0, 0)));
        assert_eq!(flight.landing_time, None);
        data::delete_flight(&mut ctx.force_get_conn(), flight).unwrap();

        // Date and landing time
        assert_eq!(
            post(r#"{"launchDate":"2024-05-01","landingTime":"11:00:00"}"#),
            Status::Created
        );
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.launch_date, date);
        assert_eq!(flight.launch_time, None);
        assert_eq!(flight.landing_time, Some(utc_datetime(2024, 5, 1, 11, 0, 0)));
        data::delete_flight(&mut ctx.force_get_conn(), flight).unwrap();

        // Implausible date
        assert_eq!(post(r#"{"launchDate":"1899-12-31"}"#), Status::BadRequest);
        assert_eq!(
            post(r#"{"launchDate":"9999-12-31","launchTime":"10:00:00"}"#),
            Status::BadRequest
        );

        // Time without date
        assert_eq!(post(r#"{"launchTime":"10:00:00"}"#), Status::BadRequest);
        assert_eq!(post(r#"{"landingTime":"11:00:00"}"#), Status::BadRequest);
        assert!(data::get_flights_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user).is_empty());
    }

    #[test]
    fn edit_midnight_flight_roundtrip() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let body = r#"{"launchDate":"2024-05-01","launchTime":"23:30:00","landingTime":"00:15:00"}"#;

        // Create flight crossing midnight
        let resp = client
            .post("/flights")
            .header(ContentType::JSON)
            .body(body)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Created);
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.landing_time, Some(utc_datetime(2024, 5, 2, 0, 15, 0)));

        // Save it again with the same values, as the form does
        let resp = client
            .post(format!("/flights/{}", flight.id))
            .header(ContentType::JSON)
            .body(body)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.launch_date, Some(civil::date(2024, 5, 1)));
        assert_eq!(flight.launch_time, Some(utc_datetime(2024, 5, 1, 23, 30, 0)));
        assert_eq!(flight.landing_time, Some(utc_datetime(2024, 5, 2, 0, 15, 0)));
    }

    #[test]
    fn edit_clear_date_and_times() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let flight = data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                launch_date: Some(civil::date(2024, 5, 1)),
                launch_time: Some(utc_datetime(2024, 5, 1, 10, 0, 0)),
                landing_time: Some(utc_datetime(2024, 5, 1, 11, 0, 0)),
                ..Default::default()
            },
            None,
        )
        .unwrap();

        let resp = client
            .post(format!("/flights/{}", flight.id))
            .header(ContentType::JSON)
            .body("{}")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.launch_date, None);
        assert_eq!(flight.launch_time, None);
        assert_eq!(flight.landing_time, None);
    }

    #[test]
    fn add_and_edit_with_empty_texts() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let empty_texts =
            r#"{"xcontestTracktype": "", "xcontestUrl": " ", "comment": " \n", "videoUrl": ""}"#;

        // Empty or whitespace-only texts are stored as no text when adding ...
        let resp = client
            .post("/flights")
            .header(ContentType::JSON)
            .body(empty_texts)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Created);
        let flight = only_flight_of_user1(&ctx);
        assert_eq!(flight.xcontest_tracktype, None);
        assert_eq!(flight.xcontest_url, None);
        assert_eq!(flight.comment, None);
        assert_eq!(flight.video_url, None);

        // ... and when editing
        diesel::update(flights::table.find(flight.id))
            .set(flights::comment.eq("Thermal at Niesen"))
            .execute(&mut *ctx.force_get_conn())
            .unwrap();
        let resp = client
            .post(format!("/flights/{}", flight.id))
            .header(ContentType::JSON)
            .body(empty_texts)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        assert_eq!(only_flight_of_user1(&ctx).comment, None);
    }

    #[test]
    fn api_returns_launch_date() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let flight = data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                launch_date: Some(civil::date(2024, 5, 1)),
                ..Default::default()
            },
            None,
        )
        .unwrap();

        // Flight details
        let resp = client
            .get(format!("/flights/{}", flight.id))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Ok);
        let json: rocket::serde::json::Value = resp.into_json().unwrap();
        assert_eq!(json["launchDate"], "2024-05-01");
        assert!(json.get("launchTime").is_none());

        // Flight list
        let resp = client
            .get("/flights")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Ok);
        let json: rocket::serde::json::Value = resp.into_json().unwrap();
        assert_eq!(json["flights"][0]["launchDate"], "2024-05-01");
        assert!(json["flights"][0].get("launchTime").is_none());
    }

    #[test]
    fn add_and_edit_with_taken_number() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let post = |url: String, body: &str| {
            client
                .post(url)
                .header(ContentType::JSON)
                .body(body)
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch()
        };
        let assert_conflict = |resp: rocket::local::blocking::LocalResponse, number: i32| {
            assert_eq!(resp.status(), Status::Conflict);
            let json: rocket::serde::json::Value = resp.into_json().unwrap();
            assert_eq!(
                json["error"]["description"],
                format!("Flight number {number} is already in use")
            );
        };

        // Add flights 1 and 2
        assert_eq!(
            post("/flights".into(), r#"{"number":1}"#).status(),
            Status::Created
        );
        assert_eq!(
            post("/flights".into(), r#"{"number":2}"#).status(),
            Status::Created
        );

        // Adding another flight 1 fails
        assert_conflict(post("/flights".into(), r#"{"number":1}"#), 1);

        // Changing the number of flight 2 to 1 fails
        let flights = data::get_flights_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let flight2 = flights.iter().find(|f| f.number == Some(2)).unwrap();
        assert_conflict(post(format!("/flights/{}", flight2.id), r#"{"number":1}"#), 1);

        // Nothing was changed
        let flights = data::get_flights_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let mut numbers: Vec<_> = flights.iter().map(|f| f.number).collect();
        numbers.sort();
        assert_eq!(numbers, vec![Some(1), Some(2)]);

        // Another user can use the same number
        let resp = client
            .post("/flights")
            .header(ContentType::JSON)
            .body(r#"{"number":1}"#)
            .private_cookie(ctx.auth_cookie_user2())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Created);
    }

    #[test]
    fn delete_flight() {
        let ctx = DbTestContext::new();
        let client = make_client();

        macro_rules! delete_flight {
            ($id:expr, $cookie:expr) => {
                client
                    .delete(format!("/flights/{}", $id))
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }

        // Add flights
        let flight1 = data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                number: Some(1),
                user_id: ctx.testuser1.user.id,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        let flight2 = data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                number: Some(2),
                user_id: ctx.testuser2.user.id,
                ..Default::default()
            },
            None,
        )
        .unwrap();

        // Delete flight 1 from user 1: OK
        let resp = delete_flight!(flight1.id, ctx.auth_cookie_user1());
        assert_eq!(resp.status(), Status::NoContent);

        // Delete flight 2 from user 1: Forbidden
        let resp = delete_flight!(flight2.id, ctx.auth_cookie_user1());
        assert_eq!(resp.status(), Status::Forbidden);

        // Delete flight 2 from user 2: OK
        let resp = delete_flight!(flight2.id, ctx.auth_cookie_user2());
        assert_eq!(resp.status(), Status::NoContent);

        // Delete non-existing flight: Not found
        let resp = delete_flight!(flight2.id, ctx.auth_cookie_user2());
        assert_eq!(resp.status(), Status::NotFound);
    }
}
