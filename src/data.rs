use std::{collections::HashMap, fmt};

use diesel::{
    dsl::{count, exists, select},
    prelude::*,
    result::{Error, QueryResult},
    sql_types::{BigInt, Bool, Double, Integer, Nullable, SmallInt, Text},
    {define_sql_function, sql_query, PgConnection},
};
use log::error;
use postgis_diesel::{sql_types::Geography, types::Point};
use regex::Regex;
use rocket_sync_db_pools::database;
use serde::Serialize;

use crate::{
    glider_names,
    models::{
        Flight, Glider, GliderEvent, GliderEventDocument, GliderEventDocumentInfo, GliderEventType,
        GliderWithStats, Igc, Location, LocationWithCount, LocationWithDistance, NewFlight, NewGlider,
        NewGliderEvent, NewGliderEventDocument, NewLocation, User, MAX_DOCUMENTS_PER_EVENT,
    },
    schema::{flights, glider_event_documents, glider_events, gliders, igcs, locations, users},
};

define_sql_function! {
    /// The pgcrypto "crypt" function.
    fn crypt(pw: Text, salt: Text) -> Text;
}

define_sql_function! {
    /// The pgcrypto "gen_salt" function.
    fn gen_salt(type_: Text, iter_count: Integer) -> Text;
}

const PW_SALT_ITERATIONS: i32 = 10;
pub const MIN_PASSWORD_LENGTH: usize = 8;

/// Database connection state object.
#[database("flugbuech")]
pub struct Database(diesel::PgConnection);

/// Return the user model with the specified user id.
pub fn get_user(conn: &mut PgConnection, id: i32) -> Option<User> {
    users::table
        .find(id)
        .first(conn)
        .map_err(|e| {
            error!("Could not query user: {}", e);
            e
        })
        .ok()
}

#[derive(Debug, PartialEq)]
pub enum RegistrationError {
    /// E-mail is invalid or already registered
    InvalidEmail,
    /// Username is invalid or already taken
    NonUniqueUsername,
    /// Password is too short
    InvalidPasswordFormat,
}

impl std::error::Error for RegistrationError {}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RegistrationError::InvalidEmail => write!(f, "Invalid e-mail format or e-mail is not unique"),
            RegistrationError::InvalidPasswordFormat => {
                write!(f, "Password is too short or does not match format")
            }
            RegistrationError::NonUniqueUsername => write!(f, "Username is not unique"),
        }
    }
}

/// Validate registration params and check for unique attributes { email, username }
pub fn validate_registration(
    conn: &mut PgConnection,
    username: &str,
    email: &str,
    password: &str,
) -> Result<(), RegistrationError> {
    validate_email(email)?;
    validate_password_format(password)?;
    validate_unique_registration_fields(conn, username, email)?;
    Ok(())
}

fn validate_unique_registration_fields(
    conn: &mut PgConnection,
    username: &str,
    email: &str,
) -> Result<(), RegistrationError> {
    let user: Option<User> = users::table
        .filter(users::username.eq(username))
        .or_filter(users::email.eq(email))
        .first(conn)
        .ok();
    match user {
        Some(user) if user.username == username => Err(RegistrationError::NonUniqueUsername),
        Some(user) if user.email == email => Err(RegistrationError::InvalidEmail),
        Some(_) => unreachable!("Returned user must match with either email or username"),
        None => Ok(()),
    }
}

/// Validates the email based on an email regex which should cover most cases
fn validate_email(email: &str) -> Result<(), RegistrationError> {
    Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$")
        .unwrap()
        .is_match(email)
        .then_some(())
        .ok_or(RegistrationError::InvalidEmail)
}

// TODO: extend with proper format check
/// Validates the password -> { length }
fn validate_password_format(password: &str) -> Result<(), RegistrationError> {
    if password.len() >= MIN_PASSWORD_LENGTH {
        Ok(())
    } else {
        Err(RegistrationError::InvalidPasswordFormat)
    }
}

/// Validate username / password combination. Return the corresponding user model if it is valid.
pub fn validate_login(conn: &mut PgConnection, username: &str, password: &str) -> Option<User> {
    users::table
        .filter(users::username.eq(username))
        .filter(users::password.eq(crypt(password, users::password)))
        .first(conn)
        .ok()
}

pub fn get_user_count(conn: &mut PgConnection) -> i64 {
    users::table
        .select(count(users::id))
        .first(conn)
        .expect("Error loading user count")
}

/// Create a user in the database. The password will be hashed.
pub fn create_user(
    conn: &mut PgConnection,
    username: impl Into<String>,
    email: impl Into<String>,
    password: impl Into<String>,
    news_opt_in: bool,
) -> User {
    diesel::insert_into(users::table)
        .values(&(
            users::username.eq(username.into()),
            users::password.eq(crypt(password.into(), gen_salt("bf", PW_SALT_ITERATIONS))),
            users::email.eq(email.into()),
            users::news_opt_in.eq(news_opt_in),
        ))
        .get_result(conn)
        .expect("Could not create user")
}

/// Update a user password, return the updated user model.
pub fn update_password(conn: &mut PgConnection, user: &User, password: impl Into<String>) -> User {
    diesel::update(user)
        .set(users::password.eq(crypt(password.into(), gen_salt("bf", PW_SALT_ITERATIONS))))
        .get_result(conn)
        .expect("Could not update user password")
}

/// Update a user's newsletter opt-in, return the updated user model.
pub fn update_news_opt_in(conn: &mut PgConnection, user: &User, opt_in: bool) -> QueryResult<User> {
    diesel::update(user)
        .set(users::news_opt_in.eq(opt_in))
        .get_result(conn)
}

/// Set the currency to preselect when the user enters costs.
pub fn update_default_currency(conn: &mut PgConnection, user: &User, currency: &str) -> QueryResult<User> {
    diesel::update(user)
        .set(users::default_currency.eq(currency))
        .get_result(conn)
}

/// Count the glider and event costs of the user whose currency is unknown.
pub fn count_costs_without_currency(conn: &mut PgConnection, user: &User) -> QueryResult<i64> {
    let glider_costs: i64 = gliders::table
        .filter(gliders::user_id.eq(user.id))
        .filter(gliders::cost.is_not_null())
        .filter(gliders::cost_currency.is_null())
        .count()
        .get_result(conn)?;
    let event_costs: i64 = glider_events::table
        .inner_join(gliders::table)
        .filter(gliders::user_id.eq(user.id))
        .filter(glider_events::cost.is_not_null())
        .filter(glider_events::cost_currency.is_null())
        .count()
        .get_result(conn)?;
    Ok(glider_costs + event_costs)
}

/// Set the currency of all glider and event costs of the user whose currency
/// is unknown. Return the number of changed costs.
pub fn set_missing_cost_currencies(
    conn: &mut PgConnection,
    user: &User,
    currency: &str,
) -> QueryResult<usize> {
    conn.transaction(|conn| {
        let glider_costs = diesel::update(gliders::table)
            .filter(gliders::user_id.eq(user.id))
            .filter(gliders::cost.is_not_null())
            .filter(gliders::cost_currency.is_null())
            .set(gliders::cost_currency.eq(currency))
            .execute(conn)?;
        let user_glider_ids = gliders::table
            .filter(gliders::user_id.eq(user.id))
            .select(gliders::id);
        let event_costs = diesel::update(glider_events::table)
            .filter(glider_events::glider_id.eq_any(user_glider_ids))
            .filter(glider_events::cost.is_not_null())
            .filter(glider_events::cost_currency.is_null())
            .set(glider_events::cost_currency.eq(currency))
            .execute(conn)?;
        Ok(glider_costs + event_costs)
    })
}

pub fn get_glider_count(conn: &mut PgConnection) -> i64 {
    gliders::table
        .select(count(gliders::id))
        .first(conn)
        .expect("Error loading glider count")
}

pub fn get_gliders_for_user(conn: &mut PgConnection, user: &User) -> Vec<Glider> {
    Glider::belonging_to(user)
        .load(conn)
        .expect("Error loading gliders")
}

/// The unique names of all gliders of a user, by glider ID. See
/// [`glider_names`](crate::glider_names) for the naming scheme.
pub fn get_glider_names_for_user(conn: &mut PgConnection, user: &User) -> HashMap<i32, String> {
    let gliders = get_gliders_for_user(conn, user);
    glider_names::glider_names(gliders.iter().map(Into::into))
}

/// Build the query for gliders with flight statistics and the next
/// inspection, derived from the latest qualifying inspection.
///
/// The flight time towards the next inspection counts the flights after the
/// inspection date. Flights on that day are not counted, as they may have
/// happened before the inspection.
///
/// The `filter` is the WHERE condition on the gliders table `g`, and `order`
/// an optional ORDER BY clause.
fn gliders_with_stats_query(filter: &str, order: &str) -> String {
    format!(
        "SELECT g.*,
                count(f.id) as flights,
                coalesce(extract(epoch from sum(f.landing_time - f.launch_time))::bigint, 0) as seconds,
                every(f.launch_time IS NOT NULL AND f.landing_time IS NOT NULL) OR count(f.id) = 0 as seconds_complete,
                next_event.due_date AS next_inspection_due_date,
                next_event.hours AS next_inspection_due_after_flight_hours,
                next_event.event_type AS next_inspection_event_type,
                next_event.event_date AS next_inspection_event_date,
                since_event.seconds AS next_inspection_flight_seconds_since,
                since_event.complete AS next_inspection_flight_seconds_since_complete
           FROM gliders g
                LEFT JOIN flights f ON g.id = f.glider_id
                LEFT JOIN LATERAL (
                    SELECT (e.event_date + make_interval(months => e.next_inspection_months))::date AS due_date,
                           e.next_inspection_hours AS hours,
                           e.event_type,
                           e.event_date
                      FROM glider_events e
                     WHERE e.glider_id = g.id
                       AND {qualifies}
                     ORDER BY e.event_date DESC, e.id DESC
                     LIMIT 1
                ) next_event ON TRUE
                LEFT JOIN LATERAL (
                    SELECT coalesce(extract(epoch from sum(s.landing_time - s.launch_time))::bigint, 0) AS seconds,
                           coalesce(every(s.launch_time IS NOT NULL AND s.landing_time IS NOT NULL), TRUE) AS complete
                      FROM flights s
                     WHERE s.glider_id = g.id
                       AND s.launch_date > next_event.event_date
                ) since_event ON TRUE
          WHERE {filter}
          GROUP BY g.id, next_event.due_date, next_event.hours, next_event.event_type,
                   next_event.event_date, since_event.seconds, since_event.complete
          {order}",
        qualifies = GliderEventType::qualifies_sql("e"),
    )
}

pub fn get_gliders_with_stats_for_user(conn: &mut PgConnection, user: &User) -> Vec<GliderWithStats> {
    sql_query(gliders_with_stats_query("g.user_id = $1", "ORDER BY g.id DESC"))
        .bind::<Integer, _>(user.id)
        .load::<GliderWithStats>(conn)
        .expect("Error loading gliders with stats")
}

pub fn get_glider_by_id(conn: &mut PgConnection, id: i32) -> Option<Glider> {
    gliders::table
        .find(id)
        .first(conn)
        .optional()
        .expect("Error loading glider by id")
}

pub fn get_glider_with_stats_by_id(conn: &mut PgConnection, id: i32) -> Option<GliderWithStats> {
    sql_query(gliders_with_stats_query("g.id = $1", ""))
        .bind::<Integer, _>(id)
        .get_result(conn)
        .expect("Error loading glider with stats by id")
}

/// Delete a glider by ID.
pub fn delete_glider_by_id(conn: &mut PgConnection, id: i32) -> QueryResult<()> {
    let delete_count = diesel::delete(gliders::table.filter(gliders::id.eq(&id))).execute(conn)?;
    assert_eq!(delete_count, 1); // Sanity check
    Ok(())
}

/// Create a new flight.
pub fn create_flight(
    conn: &mut PgConnection,
    flight: &NewFlight,
    igc: Option<Vec<u8>>,
) -> QueryResult<Flight> {
    conn.transaction::<Flight, Error, _>(|conn| {
        // Create flight
        let flight: Flight = diesel::insert_into(flights::table)
            .values(flight)
            .returning(Flight::as_returning())
            .get_result(conn)?;

        // Store IGC data
        if let Some(data) = igc {
            let val = Igc {
                flight_id: flight.id,
                data,
            };
            diesel::insert_into(igcs::table).values(val).execute(conn)?;
        }

        Ok(flight)
    })
}

/// Create multiple new flights. Return the number of rows affected.
///
/// Note: Adding an IGC file is not supported here!
pub fn create_flights(conn: &mut PgConnection, flights: &[NewFlight]) -> QueryResult<usize> {
    diesel::insert_into(flights::table).values(flights).execute(conn)
}

/// Save an updated flight in the database.
pub fn update_flight(conn: &mut PgConnection, flight: &Flight) -> QueryResult<()> {
    diesel::update(flight).set(flight).execute(conn)?;
    Ok(())
}

/// Delete a flight.
pub fn delete_flight(conn: &mut PgConnection, flight: Flight) -> QueryResult<()> {
    let delete_count = diesel::delete(&flight).execute(conn)?;
    assert_eq!(delete_count, 1); // Sanity check
    Ok(())
}

pub fn get_flight_count(conn: &mut PgConnection) -> i64 {
    flights::table
        .select(count(flights::id))
        .first(conn)
        .expect("Error loading flight count")
}

/// Retrieve all flights of a specific user.
pub fn get_flights_for_user(conn: &mut PgConnection, user: &User) -> Vec<Flight> {
    Flight::belonging_to(user)
        .select(Flight::as_select())
        .order((
            flights::number.desc(),
            flights::launch_date.desc(),
            flights::launch_time.desc(),
        ))
        .load(conn)
        .expect("Error loading flights")
}

/// Retrieve all flight numbers of a specific user.
pub fn get_flight_numbers_for_user(conn: &mut PgConnection, user: &User) -> QueryResult<Vec<i32>> {
    let numbers: Vec<Option<i32>> = Flight::belonging_to(user)
        .select(flights::number)
        .order((
            flights::number.desc(),
            flights::launch_date.desc(),
            flights::launch_time.desc(),
        ))
        .load(conn)?;
    Ok(numbers.into_iter().flatten().collect())
}

/// Retrieve flight with the specified ID.
pub fn get_flight_with_id(conn: &mut PgConnection, id: i32) -> Option<Flight> {
    flights::table
        .find(id)
        .select(Flight::as_select())
        .first(conn)
        .optional()
        .expect("Error loading flight by id")
}

/// Save an updated IGC entry in the database.
///
/// If no IGC entry existed before, add one.
pub fn update_igc(conn: &mut PgConnection, flight: &Flight, data: &[u8]) {
    let val = Igc {
        flight_id: flight.id,
        data: data.to_vec(),
    };
    diesel::insert_into(igcs::table)
        .values(val)
        .on_conflict(igcs::flight_id)
        .do_update()
        .set(igcs::data.eq(data))
        .execute(conn)
        .expect("Could not update IGC entry for flight");
}

/// Retrieve IGC data for the specified flight.
pub fn get_igc_for_flight(conn: &mut PgConnection, flight: &Flight) -> Option<Igc> {
    igcs::table
        .filter(igcs::flight_id.eq(flight.id))
        .first(conn)
        .optional()
        .expect("Error loading IGC by flight id")
}

/// Return all flight IDs of flights belonging to the specified user, where IGC
/// data is available.
pub fn get_flight_ids_with_igc_for_user(conn: &mut PgConnection, user: &User) -> Vec<i32> {
    Flight::belonging_to(user)
        .inner_join(igcs::table)
        .select(flights::id)
        .load(conn)
        .expect("Error loading flight ids with IGC for user")
}

/// Return whether or not the specified flight has associated IGC data.
pub fn flight_has_igc(conn: &mut PgConnection, flight: &Flight) -> bool {
    select(exists(igcs::table.filter(igcs::flight_id.eq(flight.id))))
        .get_result(conn)
        .expect("Error in flight_has_igc")
}

/// Retrieve all locations with the specified IDs.
pub fn get_locations_with_ids(conn: &mut PgConnection, ids: &[i32]) -> Vec<Location> {
    locations::table
        .filter(locations::id.eq_any(ids))
        .load(conn)
        .expect("Error loading locations")
}

/// Retrieve all locations for the specified user.
pub fn get_locations_for_user(conn: &mut PgConnection, user: &User) -> Vec<Location> {
    Location::belonging_to(user)
        .order(locations::name)
        .load(conn)
        .expect("Error loading locations")
}

/// Retrieve all locations for the specified user, including the number of
/// associated flights (with either launch and/or landing at that location).
///
/// Locations are sorted by name.
pub fn get_all_locations_with_stats_for_user(conn: &mut PgConnection, user: &User) -> Vec<LocationWithCount> {
    sql_query(
        "SELECT l.*, count(f.id) as count
           FROM locations l
                LEFT JOIN flights f ON f.launch_at = l.id OR f.landing_at = l.id
          WHERE l.user_id = $1
          GROUP BY l.id
          ORDER BY l.name ASC",
    )
    .bind::<Integer, _>(user.id)
    .load(conn)
    .expect("Error loading locations with stats")
}

#[derive(Debug, PartialEq)]
pub enum LocationAggregateBy {
    Launches,
    Landings,
}

/// Retrieve all visited locations for the specified user, including either
/// launch or landing count.
///
/// Entries with a count of 0 will not be included.
pub fn get_visited_locations_with_stats_for_user(
    conn: &mut PgConnection,
    user: &User,
    aggregate_by: LocationAggregateBy,
    limit: i32,
) -> Vec<LocationWithCount> {
    sql_query(format!(
        "SELECT l.*, count(f.*) as count
           FROM locations l
                LEFT JOIN flights f on f.{} = l.id
          WHERE f.user_id = $1 AND l.user_id = $1
          GROUP BY l.id
          ORDER BY count DESC
          LIMIT $2",
        match aggregate_by {
            LocationAggregateBy::Launches => "launch_at",
            LocationAggregateBy::Landings => "landing_at",
        },
    ))
    .bind::<Integer, _>(user.id)
    .bind::<Integer, _>(limit)
    .load(conn)
    .expect("Error loading locations")
}

/// Retrieve all locations for the specified user within a specified radius
/// from the specified coordinates.
pub fn get_locations_around_point(
    conn: &mut PgConnection,
    user: &User,
    lat: f64,
    lng: f64,
    max_distance_meters: f64,
) -> Vec<LocationWithDistance> {
    let point = Point {
        x: lng,
        y: lat,
        srid: None,
    };
    sql_query(
        "SELECT id, name, country, elevation, user_id, geog, ST_Distance($1, geog) AS distance
           FROM locations
          WHERE user_id = $2
            AND ST_DWithin(geog, $1, $3)
          ORDER BY distance ASC",
    )
    .bind::<Geography, _>(point)
    .bind::<Integer, _>(user.id)
    .bind::<Double, _>(max_distance_meters)
    .load(conn)
    .expect("Error loading locations")
}

/// Retrieve location with the specified ID.
pub fn get_location_by_id(conn: &mut PgConnection, id: i32) -> Option<Location> {
    locations::table
        .find(id)
        .first(conn)
        .optional()
        .expect("Error loading location by id")
}

/// Retrieve location with the specified ID and the number of associated flights.
pub fn get_location_with_flight_count_by_id(conn: &mut PgConnection, id: i32) -> Option<LocationWithCount> {
    sql_query(
        "SELECT l.*, count(f.id) as count
           FROM locations l
                LEFT JOIN flights f ON f.launch_at = l.id OR f.landing_at = l.id
          WHERE l.id = $1
          GROUP BY l.id",
    )
    .bind::<Integer, _>(id)
    .get_result(conn)
    .optional()
    .expect("Error loading location by id with flight count")
}

/// Create a new location.
pub fn create_location(conn: &mut PgConnection, location: NewLocation) -> Location {
    diesel::insert_into(locations::table)
        .values(location)
        .get_result(conn)
        .expect("Could not create location")
}

/// Save an updated location in the database.
pub fn update_location(conn: &mut PgConnection, location: &Location) {
    diesel::update(location)
        .set(location)
        .execute(conn)
        .expect("Could not update location");
}

/// Delete a location by ID.
pub fn delete_location_by_id(conn: &mut PgConnection, id: i32) -> QueryResult<()> {
    let delete_count = diesel::delete(locations::table.filter(locations::id.eq(&id))).execute(conn)?;
    assert_eq!(delete_count, 1); // Sanity check
    Ok(())
}

/// Retrieve a glider event by ID.
pub fn get_glider_event_by_id(conn: &mut PgConnection, id: i32) -> Option<GliderEvent> {
    glider_events::table
        .find(id)
        .first(conn)
        .optional()
        .expect("Error loading glider event by id")
}

/// Replace the values of a glider event. Returns [`Error::NotFound`] if the
/// event no longer exists.
pub fn update_glider_event(conn: &mut PgConnection, id: i32, event: &NewGliderEvent) -> QueryResult<()> {
    match diesel::update(glider_events::table.find(id))
        .set(event)
        .execute(conn)?
    {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// Delete a glider event. Returns [`Error::NotFound`] if the event no longer
/// exists, e.g. because it was deleted concurrently.
pub fn delete_glider_event_by_id(conn: &mut PgConnection, id: i32) -> QueryResult<()> {
    match diesel::delete(glider_events::table.filter(glider_events::id.eq(id))).execute(conn)? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// Create a new glider event.
pub fn create_glider_event(conn: &mut PgConnection, event: &NewGliderEvent) -> QueryResult<GliderEvent> {
    diesel::insert_into(glider_events::table)
        .values(event)
        .get_result(conn)
}

/// List a glider's event history, newest first.
pub fn get_glider_events_for_glider(conn: &mut PgConnection, glider_id: i32) -> Vec<GliderEvent> {
    glider_events::table
        .filter(glider_events::glider_id.eq(glider_id))
        .order((glider_events::event_date.desc(), glider_events::id.desc()))
        .load(conn)
        .expect("Error loading glider events")
}

/// Why a glider event document could not be created.
#[derive(Debug)]
pub enum CreateDocumentError {
    /// The event doesn't exist (anymore)
    EventNotFound,
    /// The event already has [`MAX_DOCUMENTS_PER_EVENT`] documents
    LimitReached,
    Database(Error),
}

impl From<Error> for CreateDocumentError {
    fn from(error: Error) -> Self {
        Self::Database(error)
    }
}

/// Attach a document to a glider event.
///
/// The event row is locked while counting, so concurrent uploads can't exceed
/// [`MAX_DOCUMENTS_PER_EVENT`].
pub fn create_glider_event_document(
    conn: &mut PgConnection,
    doc: &NewGliderEventDocument,
) -> Result<GliderEventDocumentInfo, CreateDocumentError> {
    conn.transaction(|conn| {
        glider_events::table
            .find(doc.glider_event_id)
            .select(glider_events::id)
            .for_update()
            .first::<i32>(conn)
            .optional()?
            .ok_or(CreateDocumentError::EventNotFound)?;

        let count: i64 = glider_event_documents::table
            .filter(glider_event_documents::glider_event_id.eq(doc.glider_event_id))
            .count()
            .get_result(conn)?;
        if count >= MAX_DOCUMENTS_PER_EVENT {
            return Err(CreateDocumentError::LimitReached);
        }

        Ok(diesel::insert_into(glider_event_documents::table)
            .values(doc)
            .returning(GliderEventDocumentInfo::as_select())
            .get_result(conn)?)
    })
}

/// List the metadata of all documents of a glider's events, ordered by event
/// and then document. Never loads the document data.
pub fn get_glider_event_document_infos_for_glider(
    conn: &mut PgConnection,
    glider_id: i32,
) -> Vec<GliderEventDocumentInfo> {
    glider_event_documents::table
        .inner_join(glider_events::table)
        .filter(glider_events::glider_id.eq(glider_id))
        .order((
            glider_event_documents::glider_event_id,
            glider_event_documents::id,
        ))
        .select(GliderEventDocumentInfo::as_select())
        .load(conn)
        .expect("Error loading glider event documents")
}

/// Retrieve a document, including its data, if it belongs to the event.
pub fn get_glider_event_document(
    conn: &mut PgConnection,
    event_id: i32,
    document_id: i32,
) -> Option<GliderEventDocument> {
    glider_event_documents::table
        .filter(glider_event_documents::id.eq(document_id))
        .filter(glider_event_documents::glider_event_id.eq(event_id))
        .select(GliderEventDocument::as_select())
        .first(conn)
        .optional()
        .expect("Error loading glider event document")
}

/// Delete a document of an event. Returns [`Error::NotFound`] if there is no
/// such document.
pub fn delete_glider_event_document(
    conn: &mut PgConnection,
    event_id: i32,
    document_id: i32,
) -> QueryResult<()> {
    match diesel::delete(
        glider_event_documents::table
            .filter(glider_event_documents::id.eq(document_id))
            .filter(glider_event_documents::glider_event_id.eq(event_id)),
    )
    .execute(conn)?
    {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// A short reference to a flight, enough to name it.
#[derive(Queryable, Debug)]
pub struct FlightReference {
    pub id: i32,
    pub number: Option<i32>,
    pub launch_date: Option<jiff::civil::Date>,
    /// Name of the launch location
    pub launch_at: Option<String>,
    /// Name of the landing location
    pub landing_at: Option<String>,
}

diesel::alias!(locations as launch_locations: LaunchLocations, locations as landing_locations: LandingLocations);

/// Return the history of a glider, newest first, with a reference to each
/// linked flight.
pub fn get_glider_events_with_flights_for_glider(
    conn: &mut PgConnection,
    glider_id: i32,
) -> Vec<(GliderEvent, Option<FlightReference>)> {
    glider_events::table
        .left_join(flights::table)
        .left_join(
            launch_locations.on(flights::launch_at.eq(launch_locations.field(locations::id).nullable())),
        )
        .left_join(
            landing_locations.on(flights::landing_at.eq(landing_locations.field(locations::id).nullable())),
        )
        .filter(glider_events::glider_id.eq(glider_id))
        .order((glider_events::event_date.desc(), glider_events::id.desc()))
        .select((
            glider_events::all_columns,
            (
                flights::id,
                flights::number,
                flights::launch_date,
                launch_locations.field(locations::name).nullable(),
                landing_locations.field(locations::name).nullable(),
            )
                .nullable(),
        ))
        .load(conn)
        .expect("Error loading glider events")
}

/// Return references to all flights flown with a glider, newest first.
pub fn get_flight_references_for_glider(conn: &mut PgConnection, glider_id: i32) -> Vec<FlightReference> {
    flights::table
        .left_join(
            launch_locations.on(flights::launch_at.eq(launch_locations.field(locations::id).nullable())),
        )
        .left_join(
            landing_locations.on(flights::landing_at.eq(landing_locations.field(locations::id).nullable())),
        )
        .filter(flights::glider_id.eq(glider_id))
        .order((
            flights::launch_date.desc().nulls_last(),
            flights::number.desc().nulls_last(),
            flights::id.desc(),
        ))
        .select((
            flights::id,
            flights::number,
            flights::launch_date,
            launch_locations.field(locations::name).nullable(),
            landing_locations.field(locations::name).nullable(),
        ))
        .load(conn)
        .expect("Error loading flights for glider")
}

/// Create a new glider.
pub fn create_glider(conn: &mut PgConnection, glider: NewGlider) -> QueryResult<Glider> {
    diesel::insert_into(gliders::table)
        .values(glider)
        .get_result(conn)
}

/// Save an updated glider in the database.
pub fn update_glider(conn: &mut PgConnection, glider: &Glider) -> QueryResult<()> {
    diesel::update(glider).set(glider).execute(conn).map(|_| ())
}

/// Update the "last glider" of a user.
pub fn update_user_last_glider(conn: &mut PgConnection, user: &User, glider_id: i32) {
    diesel::update(user)
        .set(users::last_glider_id.eq(glider_id))
        .execute(conn)
        .expect("Could not set user last glider id");
}

#[derive(Debug, QueryableByName)]
pub struct FlightCount {
    #[diesel(sql_type = SmallInt)]
    pub year: i16,
    #[diesel(sql_type = BigInt)]
    pub count: i64,
}

/// Get flight count per year for the specified user.
pub fn get_flight_count_per_year_for_user(conn: &mut PgConnection, user: &User) -> Vec<FlightCount> {
    sql_query(
        "SELECT date_part('year', launch_date)::smallint as year,
                count(*) as count
           FROM flights
          WHERE user_id = $1
            AND launch_date IS NOT NULL
          GROUP BY year
          ORDER BY year DESC",
    )
    .bind::<Integer, _>(user.id)
    .load::<FlightCount>(conn)
    .expect("Error loading flight count stats")
}

/// Get hike&fly count per year for the specified user.
pub fn get_hikeandfly_count_per_year_for_user(conn: &mut PgConnection, user: &User) -> Vec<FlightCount> {
    sql_query(
        "SELECT date_part('year', launch_date)::smallint as year,
                count(*) as count
           FROM flights
          WHERE user_id = $1
            AND launch_date IS NOT NULL
            AND hikeandfly = true
          GROUP BY year
          ORDER BY year DESC",
    )
    .bind::<Integer, _>(user.id)
    .load::<FlightCount>(conn)
    .expect("Error loading hike&fly count stats")
}

#[derive(Debug, QueryableByName)]
pub struct FlightTime {
    #[diesel(sql_type = SmallInt)]
    pub year: i16,
    #[diesel(sql_type = BigInt)]
    pub seconds: i64,
    /// Whether some flights lack a launch or landing time (and thus don't
    /// contribute to the flight time).
    #[diesel(sql_type = Bool)]
    pub seconds_incomplete: bool,
}

/// Get flight hours per year for the specified user.
pub fn get_flight_time_per_year_for_user(conn: &mut PgConnection, user: &User) -> Vec<FlightTime> {
    sql_query(
        "SELECT date_part('year', launch_date)::smallint as year,
                coalesce(extract(epoch from sum(landing_time - launch_time))::bigint, 0) as seconds,
                count(*) - count(landing_time - launch_time) > 0 as seconds_incomplete
           FROM flights
          WHERE user_id = $1
            AND launch_date IS NOT NULL
          GROUP BY year
          ORDER BY year DESC",
    )
    .bind::<Integer, _>(user.id)
    .load::<FlightTime>(conn)
    .expect("Error loading flight time stats")
}

pub fn get_flight_count_without_date(conn: &mut PgConnection, user: &User) -> i64 {
    Flight::belonging_to(user)
        .filter(flights::launch_date.is_null())
        .select(count(flights::id))
        .first::<i64>(conn)
        .expect("Error loading flight count without date")
}

#[derive(Debug, QueryableByName, Serialize)]
pub struct FlightDistance {
    #[diesel(sql_type = SmallInt)]
    pub year: i16,
    #[diesel(sql_type = Nullable<Integer>)]
    pub track: Option<i32>,
    #[diesel(sql_type = Bool)]
    pub track_incomplete: bool,
    #[diesel(sql_type = Nullable<Integer>)]
    pub scored: Option<i32>,
    #[diesel(sql_type = Bool)]
    pub scored_incomplete: bool,
}

/// Get flight distance per year for the specified user.
pub fn get_flight_distance_per_year_for_user(conn: &mut PgConnection, user: &User) -> Vec<FlightDistance> {
    sql_query(
        "SELECT date_part('year', launch_date)::smallint as year,
                sum(track_distance)::int as track,
                count(*) - count(track_distance) > 0 as track_incomplete,
                sum(xcontest_distance)::int as scored,
                count(*) - count(xcontest_distance) > 0 as scored_incomplete
           FROM flights
          WHERE user_id = $1
            AND launch_date IS NOT NULL
          GROUP BY year
          ORDER BY year DESC",
    )
    .bind::<Integer, _>(user.id)
    .load::<FlightDistance>(conn)
    .expect("Error loading flight distance stats")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use jiff::civil;

    use crate::{
        models::{DocumentContentType, NewGlider},
        test_utils,
    };

    use super::*;

    #[rstest]
    #[case("email.peter@gmail.com")]
    #[case("email@gmail.com")]
    #[case("em123@gmail.com")]
    #[case("em+@gmail.com")]
    fn test_valid_email(#[case] email: &str) {
        assert_eq!(validate_email(email), Ok(()));
    }

    #[rstest]
    #[case("@gmail.com", RegistrationError::InvalidEmail)]
    #[case("petergmail.com", RegistrationError::InvalidEmail)]
    fn test_invalid_email(#[case] email: &str, #[case] error: RegistrationError) {
        assert_eq!(validate_email(email), Err(error));
    }

    #[rstest]
    #[case("email@email.ch", "user", Ok(()))]
    #[case("example@example.com", "testuser1", Err(RegistrationError::NonUniqueUsername))]
    #[case("user1@example.com", "username", Err(RegistrationError::InvalidEmail))]
    fn test_duplicate_username(
        #[case] email: &str,
        #[case] username: &str,
        #[case] result: Result<(), RegistrationError>,
    ) {
        let ctx = test_utils::DbTestContext::new();
        assert_eq!(
            validate_unique_registration_fields(&mut ctx.force_get_conn(), username, email),
            result
        );
    }

    #[rstest]
    #[case("password123")]
    #[case("password")]
    fn test_valid_password_format(#[case] password: &str) {
        assert_eq!(validate_password_format(password), Ok(()));
    }

    #[rstest]
    #[case("passwor")]
    #[case("")]
    fn test_invalid_password_format(#[case] password: &str) {
        assert_eq!(
            validate_password_format(password),
            Err(RegistrationError::InvalidPasswordFormat)
        );
    }

    #[test]
    fn test_get_gliders_for_user() {
        let ctx = test_utils::DbTestContext::new();

        // No gliders
        let a = get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(a.len(), 0);

        // Create some gliders
        diesel::insert_into(gliders::table)
            .values(vec![
                NewGlider {
                    user_id: ctx.testuser1.user.id,
                    model: "Epsilon 8 23".into(),
                    manufacturer: "Advance".into(),
                    ..Default::default()
                },
                NewGlider {
                    user_id: ctx.testuser1.user.id,
                    model: "Green S".into(),
                    manufacturer: "Team5".into(),
                    ..Default::default()
                },
                NewGlider {
                    user_id: ctx.testuser2.user.id,
                    model: "Pi 2".into(),
                    manufacturer: "Advance".into(),
                    ..Default::default()
                },
            ])
            .execute(&mut *ctx.force_get_conn())
            .expect("Could not create gliders");

        let a1 = get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let a2 = get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser2.user);
        assert_eq!(
            a1.iter().map(|a| a.model.clone()).collect::<Vec<_>>(),
            vec!["Epsilon 8 23".to_string(), "Green S".to_string()],
        );
        assert_eq!(
            a2.iter().map(|a| a.model.clone()).collect::<Vec<_>>(),
            vec!["Pi 2".to_string()],
        );
    }

    #[test]
    fn validate_login_invalid_no_user() {
        let ctx = test_utils::DbTestContext::new();
        // No user exists, this must fail
        let user = validate_login(&mut ctx.force_get_conn(), "foobar", "bazbong");
        assert!(user.is_none());
    }

    #[test]
    fn validate_login_invalid_bad_password() {
        let ctx = test_utils::DbTestContext::new();
        // Wrong password, this must fail
        let user = validate_login(&mut ctx.force_get_conn(), &ctx.testuser1.user.username, "bazbong");
        assert!(user.is_none());
    }

    #[test]
    fn validate_login_invalid_correct_password() {
        let ctx = test_utils::DbTestContext::new();
        // Correct password, this should succeed
        let user = validate_login(
            &mut ctx.force_get_conn(),
            &ctx.testuser1.user.username,
            &ctx.testuser1.password,
        );
        assert!(user.is_some());
        assert_eq!(user.unwrap().id, ctx.testuser1.user.id);
    }

    #[test]
    fn update_login_password() {
        let ctx = test_utils::DbTestContext::new();

        let oldpass = ctx.testuser1.password.clone();
        let newpass = "aabbccdd".to_string();
        assert_ne!(oldpass, newpass);

        // Correct password, this should succeed
        let user = validate_login(&mut ctx.force_get_conn(), &ctx.testuser1.user.username, &oldpass);
        assert!(user.is_some());

        // Change password
        update_password(&mut ctx.force_get_conn(), &user.unwrap(), &newpass);

        // Old password should not work anymore
        let user2 = validate_login(&mut ctx.force_get_conn(), &ctx.testuser1.user.username, &oldpass);
        assert!(user2.is_none());

        // New password should work
        let user3 = validate_login(&mut ctx.force_get_conn(), &ctx.testuser1.user.username, &newpass);
        assert!(user3.is_some());
    }

    #[test]
    fn test_get_visited_locations_with_stats_for_user() {
        let ctx = test_utils::DbTestContext::new();

        // No locations
        let l = get_visited_locations_with_stats_for_user(
            &mut ctx.force_get_conn(),
            &ctx.testuser1.user,
            LocationAggregateBy::Launches,
            99,
        );
        assert_eq!(l.len(), 0);

        // Locations, but no associated flights
        let locations = diesel::insert_into(locations::table)
            .values(vec![
                NewLocation {
                    name: "Selun".into(),
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewLocation {
                    name: "Etzel".into(),
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewLocation {
                    name: "Altendorf".into(),
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewLocation {
                    name: "Hummel".into(),
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewLocation {
                    name: "Stöcklichrüz".into(),
                    user_id: ctx.testuser2.user.id,
                    ..Default::default()
                },
                NewLocation {
                    name: "Pfäffikon".into(),
                    user_id: ctx.testuser2.user.id,
                    ..Default::default()
                },
            ])
            .get_results::<Location>(&mut *ctx.force_get_conn())
            .expect("Could not create flight");
        let l = get_visited_locations_with_stats_for_user(
            &mut ctx.force_get_conn(),
            &ctx.testuser1.user,
            LocationAggregateBy::Launches,
            99,
        );
        assert_eq!(l.len(), 0);

        // Add some flights
        diesel::insert_into(flights::table)
            .values(vec![
                NewFlight {
                    // Selun - Unknown
                    user_id: ctx.testuser1.user.id,
                    launch_at: Some(locations[0].id),
                    landing_at: None,
                    ..Default::default()
                },
                NewFlight {
                    // Selun - Altendorf
                    user_id: ctx.testuser1.user.id,
                    launch_at: Some(locations[0].id),
                    landing_at: Some(locations[2].id),
                    ..Default::default()
                },
                NewFlight {
                    // Selun - Altendorf
                    user_id: ctx.testuser1.user.id,
                    launch_at: Some(locations[0].id),
                    landing_at: Some(locations[2].id),
                    ..Default::default()
                },
                NewFlight {
                    // Etzel - Altendorf
                    user_id: ctx.testuser1.user.id,
                    launch_at: Some(locations[1].id),
                    landing_at: Some(locations[2].id),
                    ..Default::default()
                },
                NewFlight {
                    // Etzel - Etzel (toplanding)
                    user_id: ctx.testuser1.user.id,
                    launch_at: Some(locations[1].id),
                    landing_at: Some(locations[1].id),
                    ..Default::default()
                },
                NewFlight {
                    // Stöcklichrüz - Pfäffikon (other user)
                    user_id: ctx.testuser2.user.id,
                    launch_at: Some(locations[4].id),
                    landing_at: Some(locations[5].id),
                    ..Default::default()
                },
            ])
            .execute(&mut *ctx.force_get_conn())
            .expect("Could not create flight");
        let l_launches = get_visited_locations_with_stats_for_user(
            &mut ctx.force_get_conn(),
            &ctx.testuser1.user,
            LocationAggregateBy::Launches,
            99,
        )
        .into_iter()
        .map(|l| (l.name, l.count))
        .collect::<Vec<_>>();
        assert_eq!(l_launches, vec![("Selun".into(), 3), ("Etzel".into(), 2)]);
        let l_landings = get_visited_locations_with_stats_for_user(
            &mut ctx.force_get_conn(),
            &ctx.testuser1.user,
            LocationAggregateBy::Landings,
            99,
        )
        .into_iter()
        .map(|l| (l.name, l.count))
        .collect::<Vec<_>>();
        assert_eq!(l_landings, vec![("Altendorf".into(), 3), ("Etzel".into(), 1)]);
    }

    #[test]
    fn test_get_flight_ids_with_igc_for_user() {
        let ctx = test_utils::DbTestContext::new();

        // No flights with IGC
        let ids = get_flight_ids_with_igc_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(ids.len(), 0);

        // Add some flights
        let flights = diesel::insert_into(flights::table)
            .values(vec![
                NewFlight {
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewFlight {
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewFlight {
                    user_id: ctx.testuser1.user.id,
                    ..Default::default()
                },
                NewFlight {
                    user_id: ctx.testuser2.user.id,
                    ..Default::default()
                },
            ])
            .returning(Flight::as_returning())
            .get_results(&mut *ctx.force_get_conn())
            .expect("Could not create flights");

        // Still no flights with IGC
        let ids = get_flight_ids_with_igc_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(ids.len(), 0);

        // Add some IGC files
        for i in &[0, 2, 3] {
            diesel::insert_into(igcs::table)
                .values(&(igcs::flight_id.eq(flights[*i].id), igcs::data.eq(vec![1, 2, 3])))
                .execute(&mut *ctx.force_get_conn())
                .expect("Could not create IGC entry");
        }

        // Two IGC files for user 1
        let result = get_flight_ids_with_igc_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(result, vec![flights[0].id, flights[2].id]);

        // One IGC file for user 2
        let result = get_flight_ids_with_igc_for_user(&mut ctx.force_get_conn(), &ctx.testuser2.user);
        assert_eq!(result, vec![flights[3].id]);
    }

    #[test]
    fn flight_date_time_constraints() {
        let ctx = test_utils::DbTestContext::new();
        let date = |y, m, d| civil::date(y, m, d);
        let utc = |y, m, d, h, min| test_utils::utc_datetime(y, m, d, h, min, 0);
        let insert = |launch_date, launch_time, landing_time| {
            create_flights(
                &mut ctx.force_get_conn(),
                &[NewFlight {
                    user_id: ctx.testuser1.user.id,
                    launch_date,
                    launch_time,
                    landing_time,
                    ..Default::default()
                }],
            )
        };

        // Valid combinations
        assert!(insert(None, None, None).is_ok());
        assert!(insert(Some(date(2024, 5, 1)), None, None).is_ok());
        assert!(insert(Some(date(2024, 5, 1)), Some(utc(2024, 5, 1, 10, 0)), None).is_ok());
        assert!(insert(Some(date(2024, 5, 1)), None, Some(utc(2024, 5, 1, 0, 30))).is_ok());
        assert!(insert(
            Some(date(2024, 5, 1)),
            Some(utc(2024, 5, 1, 10, 0)),
            Some(utc(2024, 5, 1, 11, 0))
        )
        .is_ok());
        assert!(insert(
            Some(date(2024, 5, 1)),
            Some(utc(2024, 5, 1, 23, 30)),
            Some(utc(2024, 5, 2, 0, 15))
        )
        .is_ok());
        assert!(insert(
            Some(date(2024, 5, 1)),
            Some(utc(2024, 5, 1, 10, 0)),
            Some(utc(2024, 5, 1, 10, 0))
        )
        .is_ok());

        // Time without date
        assert!(insert(None, Some(utc(2024, 5, 1, 10, 0)), None).is_err());
        assert!(insert(None, None, Some(utc(2024, 5, 1, 10, 0))).is_err());

        // Launch time not on launch date
        assert!(insert(Some(date(2024, 5, 2)), Some(utc(2024, 5, 1, 10, 0)), None).is_err());

        // Landing time without launch time must be on launch date
        assert!(insert(Some(date(2024, 5, 1)), None, Some(utc(2024, 5, 2, 0, 30))).is_err());

        // Landing before launch
        assert!(insert(
            Some(date(2024, 5, 1)),
            Some(utc(2024, 5, 1, 10, 0)),
            Some(utc(2024, 5, 1, 9, 0))
        )
        .is_err());

        // Landing 24h or more after launch
        assert!(insert(
            Some(date(2024, 5, 1)),
            Some(utc(2024, 5, 1, 10, 0)),
            Some(utc(2024, 5, 2, 10, 0))
        )
        .is_err());
    }

    #[test]
    fn stats_include_date_only_flights() {
        let ctx = test_utils::DbTestContext::new();
        let user = &ctx.testuser1.user;
        let date = |y, m, d| Some(civil::date(y, m, d));
        let utc = |y, m, d, h| Some(test_utils::utc_datetime(y, m, d, h, 0, 0));
        create_flights(
            &mut ctx.force_get_conn(),
            &[
                // Complete flight in 2023
                NewFlight {
                    user_id: user.id,
                    launch_date: date(2023, 6, 1),
                    launch_time: utc(2023, 6, 1, 10),
                    landing_time: utc(2023, 6, 1, 11),
                    ..Default::default()
                },
                // Date only in 2023
                NewFlight {
                    user_id: user.id,
                    launch_date: date(2023, 7, 1),
                    ..Default::default()
                },
                // Date and launch time only in 2024
                NewFlight {
                    user_id: user.id,
                    launch_date: date(2024, 1, 5),
                    launch_time: utc(2024, 1, 5, 10),
                    ..Default::default()
                },
                // No date
                NewFlight {
                    user_id: user.id,
                    ..Default::default()
                },
                // Complete flight in 2022
                NewFlight {
                    user_id: user.id,
                    launch_date: date(2022, 8, 1),
                    launch_time: utc(2022, 8, 1, 10),
                    landing_time: utc(2022, 8, 1, 12),
                    ..Default::default()
                },
            ],
        )
        .unwrap();

        let counts: Vec<(i16, i64)> = get_flight_count_per_year_for_user(&mut ctx.force_get_conn(), user)
            .into_iter()
            .map(|c| (c.year, c.count))
            .collect();
        assert_eq!(counts, vec![(2024, 1), (2023, 2), (2022, 1)]);

        // Flight time only includes flights with both times, so it is incomplete
        // in years with flights that lack a launch or landing time.
        let times: Vec<(i16, i64, bool)> = get_flight_time_per_year_for_user(&mut ctx.force_get_conn(), user)
            .into_iter()
            .map(|t| (t.year, t.seconds, t.seconds_incomplete))
            .collect();
        assert_eq!(
            times,
            vec![(2024, 0, true), (2023, 3600, true), (2022, 7200, false)]
        );

        assert_eq!(get_flight_count_without_date(&mut ctx.force_get_conn(), user), 1);

        // Unnumbered flights are sorted by date descending, flights without date first
        let dates: Vec<Option<civil::Date>> = get_flights_for_user(&mut ctx.force_get_conn(), user)
            .into_iter()
            .map(|f| f.launch_date)
            .collect();
        assert_eq!(
            dates,
            vec![
                None,
                date(2024, 1, 5),
                date(2023, 7, 1),
                date(2023, 6, 1),
                date(2022, 8, 1)
            ]
        );
    }

    fn create_test_glider(ctx: &test_utils::DbTestContext) -> Glider {
        create_glider(
            &mut ctx.force_get_conn(),
            NewGlider {
                user_id: ctx.testuser1.user.id,
                model: "Green S".into(),
                manufacturer: "Team5".into(),
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn create_test_event(ctx: &test_utils::DbTestContext, glider_id: i32) -> GliderEvent {
        create_glider_event(
            &mut ctx.force_get_conn(),
            &NewGliderEvent {
                glider_id,
                event_type: GliderEventType::Other,
                event_date: civil::date(2024, 5, 1),
                performed_by: None,
                cost: None,
                cost_currency: None,
                notes: None,
                flight_id: None,
                counts_for_next_inspection: false,
                next_inspection_months: None,
                next_inspection_hours: None,
            },
        )
        .unwrap()
    }

    fn new_test_document(event_id: i32) -> NewGliderEventDocument {
        let data = b"%PDF-1.4 x".to_vec();
        NewGliderEventDocument {
            glider_event_id: event_id,
            filename: "report.pdf".into(),
            content_type: DocumentContentType::Pdf,
            size_bytes: data.len() as i32,
            data,
        }
    }

    #[test]
    fn document_create_list_get_delete() {
        let ctx = test_utils::DbTestContext::new();
        let glider = create_test_glider(&ctx);
        let event = create_test_event(&ctx, glider.id);
        let conn = &mut *ctx.force_get_conn();

        let info = create_glider_event_document(conn, &new_test_document(event.id)).unwrap();
        assert_eq!(info.size_bytes, 10);
        assert_eq!(info.filename, "report.pdf");
        assert_eq!(info.content_type, DocumentContentType::Pdf);
        assert_eq!(info.glider_event_id, event.id);

        assert_eq!(
            get_glider_event_document_infos_for_glider(conn, glider.id),
            vec![info.clone()]
        );
        let doc = get_glider_event_document(conn, event.id, info.id).unwrap();
        assert_eq!(doc.data, b"%PDF-1.4 x");

        assert!(delete_glider_event_document(conn, event.id, info.id).is_ok());
        assert!(matches!(
            delete_glider_event_document(conn, event.id, info.id),
            Err(Error::NotFound)
        ));
        assert!(get_glider_event_document(conn, event.id, info.id).is_none());
    }

    #[test]
    fn document_limit_per_event() {
        let ctx = test_utils::DbTestContext::new();
        let glider = create_test_glider(&ctx);
        let event = create_test_event(&ctx, glider.id);
        let other_event = create_test_event(&ctx, glider.id);
        let conn = &mut *ctx.force_get_conn();

        for _ in 0..MAX_DOCUMENTS_PER_EVENT {
            create_glider_event_document(conn, &new_test_document(event.id)).unwrap();
        }
        assert!(matches!(
            create_glider_event_document(conn, &new_test_document(event.id)),
            Err(CreateDocumentError::LimitReached)
        ));
        assert!(create_glider_event_document(conn, &new_test_document(other_event.id)).is_ok());
    }

    #[test]
    fn document_missing_event() {
        let ctx = test_utils::DbTestContext::new();
        let conn = &mut *ctx.force_get_conn();
        assert!(matches!(
            create_glider_event_document(conn, &new_test_document(12345)),
            Err(CreateDocumentError::EventNotFound)
        ));
    }

    #[test]
    fn documents_cascade() {
        let ctx = test_utils::DbTestContext::new();
        let glider = create_test_glider(&ctx);
        let event = create_test_event(&ctx, glider.id);
        let other_event = create_test_event(&ctx, glider.id);
        let conn = &mut *ctx.force_get_conn();

        create_glider_event_document(conn, &new_test_document(event.id)).unwrap();
        create_glider_event_document(conn, &new_test_document(other_event.id)).unwrap();

        delete_glider_event_by_id(conn, event.id).unwrap();
        let infos = get_glider_event_document_infos_for_glider(conn, glider.id);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].glider_event_id, other_event.id);

        diesel::delete(gliders::table.find(glider.id))
            .execute(conn)
            .unwrap();
        let remaining: i64 = glider_event_documents::table.count().get_result(conn).unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn document_get_wrong_event() {
        let ctx = test_utils::DbTestContext::new();
        let glider = create_test_glider(&ctx);
        let event = create_test_event(&ctx, glider.id);
        let other_event = create_test_event(&ctx, glider.id);
        let conn = &mut *ctx.force_get_conn();

        let info = create_glider_event_document(conn, &new_test_document(event.id)).unwrap();
        assert!(get_glider_event_document(conn, other_event.id, info.id).is_none());
        assert!(matches!(
            delete_glider_event_document(conn, other_event.id, info.id),
            Err(Error::NotFound)
        ));
    }

    #[test]
    fn document_limit_concurrent() {
        let ctx = test_utils::DbTestContext::new();
        let glider = create_test_glider(&ctx);
        let event = create_test_event(&ctx, glider.id);
        for _ in 0..MAX_DOCUMENTS_PER_EVENT - 1 {
            create_glider_event_document(&mut ctx.force_get_conn(), &new_test_document(event.id)).unwrap();
        }

        // Use separate connections, the test context's connection is shared.
        // The context stays alive, so the database mutex stays held.
        let database_url = std::env::var("TEST_DATABASE_URL").unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let url = database_url.clone();
                let barrier = barrier.clone();
                let event_id = event.id;
                std::thread::spawn(move || {
                    let mut conn = PgConnection::establish(&url).unwrap();
                    barrier.wait();
                    create_glider_event_document(&mut conn, &new_test_document(event_id))
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| matches!(r, Err(CreateDocumentError::LimitReached)))
                .count(),
            1
        );
        let count: i64 = glider_event_documents::table
            .count()
            .get_result(&mut *ctx.force_get_conn())
            .unwrap();
        assert_eq!(count, MAX_DOCUMENTS_PER_EVENT);
    }
}
