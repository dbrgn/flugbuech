//! Glider views.

use diesel::result::{DatabaseErrorKind, Error as DieselError};
use jiff::civil;
use rocket::{delete, error, get, http::Status, post, routes, serde::json::Json, Route};
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    currency::validate_cost_currency,
    data,
    glider_names::glider_names,
    models::{Glider, GliderCertification, GliderEventType, GliderWithStats, NewGlider},
    normalize_optional_text,
    responders::{ApiError, RocketError},
};

// Forms

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GliderCreateUpdateForm {
    manufacturer: String,
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<String>, // ISO date (e.g. 2010-11-30) // TODO: Use OptionResult<civil::Date>
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<String>, // ISO date (e.g. 2010-11-30) // TODO: Use OptionResult<civil::Date>
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost_currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    serial_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    certification: Option<GliderCertification>,
    /// Certified takeoff weight range, e.g. "75-95 kg"
    #[serde(skip_serializing_if = "Option::is_none")]
    weight_range: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year_of_manufacture: Option<i32>,
    /// Flights before the glider was logged here
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_flights: Option<i32>,
    /// Whole flight hours before the glider was logged here
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_hours: Option<i32>,
}

/// Range of plausible years of manufacture, also enforced by a database
/// constraint.
const YEAR_OF_MANUFACTURE_RANGE: std::ops::RangeInclusive<i32> = 1900..=2100;

impl GliderCreateUpdateForm {
    /// Check the value ranges, returning the reason if they are invalid.
    fn validate(&self) -> Result<(), &'static str> {
        if self.cost.is_some_and(|cost| cost < 0) {
            return Err("negative cost");
        }
        validate_cost_currency(self.cost, self.cost_currency.as_deref())?;
        if self
            .year_of_manufacture
            .is_some_and(|year| !YEAR_OF_MANUFACTURE_RANGE.contains(&year))
        {
            return Err("year of manufacture out of range");
        }
        if self.prior_flights.is_some_and(|flights| flights < 0)
            || self.prior_hours.is_some_and(|hours| hours < 0)
        {
            return Err("negative prior flights or hours");
        }
        Ok(())
    }

    /// The glider values to store for this form, with normalized texts.
    fn into_new_glider(self, user_id: i32) -> NewGlider {
        NewGlider {
            user_id,
            manufacturer: self.manufacturer,
            model: self.model,
            since: self
                .since
                .and_then(|strval| civil::Date::strptime("%Y-%m-%d", &strval).ok()),
            until: self
                .until
                .and_then(|strval| civil::Date::strptime("%Y-%m-%d", &strval).ok()),
            source: normalize_optional_text(self.source),
            cost: self.cost,
            cost_currency: self.cost_currency,
            comment: normalize_optional_text(self.comment),
            serial_number: normalize_optional_text(self.serial_number),
            size: normalize_optional_text(self.size),
            color: normalize_optional_text(self.color),
            certification: self.certification,
            weight_range: normalize_optional_text(self.weight_range),
            year_of_manufacture: self.year_of_manufacture,
            prior_flights: self.prior_flights,
            prior_hours: self.prior_hours,
        }
    }
}

// API types

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiGlider {
    id: i32,
    /// Unique name, see [`glider_names`](crate::glider_names)
    name: String,
    manufacturer: String,
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<String>, // ISO date (e.g. 2010-11-30) // TODO: Use OptionResult<civil::Date>
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<String>, // ISO date (e.g. 2010-11-30) // TODO: Use OptionResult<civil::Date>
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost_currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    serial_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    certification: Option<GliderCertification>,
    /// Certified takeoff weight range, e.g. "75-95 kg"
    #[serde(skip_serializing_if = "Option::is_none")]
    weight_range: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year_of_manufacture: Option<i32>,
    /// Flights before the glider was logged here
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_flights: Option<i32>,
    /// Whole flight hours before the glider was logged here
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_hours: Option<i32>,
    stats: ApiGliderStats,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_inspection: Option<ApiNextInspection>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ApiNextInspection {
    #[serde(skip_serializing_if = "Option::is_none")]
    due_date: Option<String>,
    /// Flight hours after the source inspection
    #[serde(skip_serializing_if = "Option::is_none")]
    due_after_flight_hours: Option<i32>,
    /// Known flight time after the source inspection
    flight_seconds_since_inspection: i64,
    /// Whether all flights after the source inspection have launch and landing times
    flight_seconds_since_inspection_complete: bool,
    /// The inspection that set these thresholds
    source: ApiInspectionSource,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ApiInspectionSource {
    event_type: GliderEventType,
    event_date: civil::Date,
}

impl ApiGlider {
    fn new(glider: GliderWithStats, name: String) -> Self {
        ApiGlider {
            id: glider.id,
            name,
            manufacturer: glider.manufacturer,
            model: glider.model,
            since: glider.since.map(|date| date.to_string()),
            until: glider.until.map(|date| date.to_string()),
            source: glider.source,
            cost: glider.cost,
            cost_currency: glider.cost_currency,
            comment: glider.comment,
            serial_number: glider.serial_number,
            size: glider.size,
            color: glider.color,
            certification: glider.certification,
            weight_range: glider.weight_range,
            year_of_manufacture: glider.year_of_manufacture,
            prior_flights: glider.prior_flights,
            prior_hours: glider.prior_hours,
            stats: ApiGliderStats {
                flights: glider.flights,
                seconds: glider.seconds,
                seconds_complete: glider.seconds_complete,
            },
            next_inspection: match (
                glider.next_inspection_due_date,
                glider.next_inspection_due_after_flight_hours,
                glider.next_inspection_event_type,
                glider.next_inspection_event_date,
            ) {
                (None, None, ..) | (_, _, None, _) | (_, _, _, None) => None,
                (due_date, due_after_flight_hours, Some(event_type), Some(event_date)) => {
                    Some(ApiNextInspection {
                        due_date: due_date.map(|date| date.to_string()),
                        due_after_flight_hours,
                        flight_seconds_since_inspection: glider.next_inspection_flight_seconds_since,
                        flight_seconds_since_inspection_complete: glider
                            .next_inspection_flight_seconds_since_complete,
                        source: ApiInspectionSource {
                            event_type,
                            event_date,
                        },
                    })
                }
            },
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiGliderStats {
    flights: i64,
    seconds: i64,
    seconds_complete: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiGliders {
    /// List of user's gliders.
    gliders: Vec<ApiGlider>,
    /// The user's last used glider ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_glider_id: Option<i32>,
}

/// Map a database error from saving a glider to an API error.
///
/// A unique violation means that the user already has a glider with the same
/// serial number.
fn glider_save_error(error: DieselError, action: &str) -> (Status, Json<RocketError>) {
    if let DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, _) = error {
        return RocketError::new(
            Status::Conflict,
            "Conflict",
            "You already have a glider with the same serial number.",
        );
    }
    error!("Could not {action} glider: {error:?}");
    RocketError::new(
        Status::InternalServerError,
        "InternalServerError",
        "Internal server error",
    )
}

// API endpoints

#[get("/gliders")]
pub async fn list(database: data::Database, user: auth::AuthUser) -> Json<ApiGliders> {
    let user = user.into_inner();

    // Get all gliders for user
    let gliders = database
        .run({
            let user = user.clone();
            move |db| data::get_gliders_with_stats_for_user(db, &user)
        })
        .await;
    let mut names = glider_names(gliders.iter().map(Into::into));
    let gliders = gliders
        .into_iter()
        .map(|glider| {
            let name = names.remove(&glider.id).unwrap_or_default();
            ApiGlider::new(glider, name)
        })
        .collect();

    Json(ApiGliders {
        gliders,
        last_glider_id: user.last_glider_id,
    })
}

#[get("/gliders", rank = 2)]
pub fn list_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/gliders", data = "<data>")]
pub async fn add(
    user: auth::AuthUser,
    database: data::Database,
    data: Json<GliderCreateUpdateForm>,
) -> Result<Status, (Status, Json<RocketError>)> {
    log::debug!("gliders::add");
    let user = user.into_inner();

    // Validate and create model
    let form = data.into_inner();
    if let Err(reason) = form.validate() {
        log::info!("Rejected glider request: {reason}");
        return Err(RocketError::new(
            Status::UnprocessableEntity,
            "UnprocessableEntity",
            reason,
        ));
    }
    let glider = form.into_new_glider(user.id);

    // Create database entry
    database
        .run(move |db| data::create_glider(db, glider))
        .await
        .map_err(|e| glider_save_error(e, "create"))?;
    log::info!("Created glider for user {}", user.id);
    Ok(Status::Created)
}

#[post("/gliders", rank = 2)]
pub fn add_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/gliders/<id>", data = "<data>")]
pub async fn edit(
    user: auth::AuthUser,
    database: data::Database,
    id: i32,
    data: Json<GliderCreateUpdateForm>,
) -> Result<Status, (Status, Json<RocketError>)> {
    let user = user.into_inner();

    // Validate
    let form = data.into_inner();
    if let Err(reason) = form.validate() {
        log::info!("Rejected glider request: {reason}");
        return Err(RocketError::new(
            Status::UnprocessableEntity,
            "UnprocessableEntity",
            reason,
        ));
    }

    // Get glider
    let glider = database
        .run(move |db| data::get_glider_by_id(db, id))
        .await
        .ok_or_else(|| RocketError::new(Status::NotFound, "NotFound", "Glider not found"))?;

    // Ownership check
    if glider.user_id != user.id {
        // TODO: Don't leak this information, use ApiError::NotFound instead
        return Err(RocketError::new(
            Status::Forbidden,
            "Forbidden",
            "This glider belongs to another user",
        ));
    }

    // Update model
    let new = form.into_new_glider(glider.user_id);
    let glider = Glider {
        id: glider.id,
        user_id: glider.user_id,
        manufacturer: new.manufacturer,
        model: new.model,
        since: new.since,
        until: new.until,
        source: new.source,
        cost: new.cost,
        cost_currency: new.cost_currency,
        comment: new.comment,
        serial_number: new.serial_number,
        size: new.size,
        color: new.color,
        certification: new.certification,
        weight_range: new.weight_range,
        year_of_manufacture: new.year_of_manufacture,
        prior_flights: new.prior_flights,
        prior_hours: new.prior_hours,
    };

    // Update database
    database
        .run(move |db| data::update_glider(db, &glider))
        .await
        .map_err(|e| glider_save_error(e, "update"))?;
    Ok(Status::NoContent)
}

#[post("/gliders/<id>", rank = 2)]
#[allow(unused_variables)]
pub fn edit_nologin(id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

#[delete("/gliders/<id>")]
pub async fn delete(user: auth::AuthUser, database: data::Database, id: i32) -> Result<Status, Status> {
    let user = user.into_inner();

    // Get data
    let glider = match database
        .run(move |db| data::get_glider_with_stats_by_id(db, id))
        .await
    {
        Some(location) => location,
        None => return Err(Status::NotFound),
    };

    // Ownership check
    if glider.user_id != user.id {
        return Err(Status::Forbidden);
    }

    // Ensure that no related flights exist
    if glider.flights > 0 {
        return Err(Status::Conflict);
    }

    // Delete database entry
    database
        .run(move |db| data::delete_glider_by_id(db, id))
        .await
        .map(|()| {
            log::info!("Deleted glider with ID {}", id);
            Status::NoContent
        })
        .map_err(|e| {
            log::error!("Could not delete glider with ID {}: {}", id, e);
            Status::InternalServerError
        })
}

#[delete("/gliders/<id>", rank = 2)]
#[allow(unused_variables)]
pub fn delete_nologin(id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![
        list,
        list_nologin,
        add,
        add_nologin,
        edit,
        edit_nologin,
        delete,
        delete_nologin,
    ]
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::{civil, Timestamp};
    use rocket::{self, http::ContentType, local::blocking::Client};

    use crate::{
        models::{GliderEventType, NewFlight, NewGliderEvent},
        test_utils::{make_test_config, utc_datetime, DbTestContext},
        utc_date,
    };

    use super::*;

    /// Create a new test client. Cookie tracking is disabled.
    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", api_routes());
        Client::untracked(app).expect("valid rocket instance")
    }

    #[test]
    fn add_glider_constraints() {
        let ctx = DbTestContext::new();
        let client = make_client();

        // No gliders
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g.len(), 0);

        macro_rules! add_glider {
            ($body:expr, $cookie:expr) => {
                client
                    .post("/gliders")
                    .header(ContentType::JSON)
                    .body($body)
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }

        // Add glider
        let resp = add_glider!(
            r#"{"manufacturer": "Advance", "model": "Epsilon 8"}"#,
            ctx.auth_cookie_user1()
        );
        assert_eq!(resp.status(), Status::Created);

        // Verify database
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].manufacturer, "Advance");
        assert_eq!(g[0].model, "Epsilon 8");

        // Another user can add the same glider
        assert_eq!(
            data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser2.user).len(),
            0,
        );
        let resp = add_glider!(
            r#"{"manufacturer": "Advance", "model": "Epsilon 8"}"#,
            ctx.auth_cookie_user2()
        );
        assert_eq!(resp.status(), Status::Created);
        assert_eq!(
            data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser2.user).len(),
            1,
        );
    }

    #[test]
    fn glider_names_and_serial_number_uniqueness() {
        let ctx = DbTestContext::new();
        let client = make_client();

        macro_rules! save_glider {
            ($url:expr, $body:expr, $cookie:expr) => {
                client
                    .post($url)
                    .header(ContentType::JSON)
                    .body($body)
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }
        let error_reason = |resp: rocket::local::blocking::LocalResponse| {
            let body: rocket::serde::json::Value = resp.into_json().unwrap();
            body["error"]["reason"].as_str().unwrap().to_owned()
        };

        // The same model can be added several times, e.g. when buying it again
        for body in [
            r#"{"manufacturer": "Advance", "model": "Xi", "size": "21"}"#,
            r#"{"manufacturer": "Advance", "model": "Xi", "size": "23", "serialNumber": "XI-1234"}"#,
            r#"{"manufacturer": "Advance", "model": "Xi", "size": "23", "since": "2024-03-01"}"#,
        ] {
            let resp = save_glider!("/gliders", body, ctx.auth_cookie_user1());
            assert_eq!(resp.status(), Status::Created, "add {body}");
        }

        // Gliders with the same name get a suffix to tell them apart
        let resp = client
            .get("/gliders")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        let mut names: Vec<_> = resp
            .into_json::<ApiGliders>()
            .unwrap()
            .gliders
            .into_iter()
            .map(|glider| glider.name)
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "Advance Xi (21)",
                "Advance Xi (23, 2024)",
                "Advance Xi (23, XI-1234)"
            ]
        );

        // The serial number is unique per user
        let duplicate = r#"{"manufacturer": "Advance", "model": "Pi 3", "serialNumber": "XI-1234"}"#;
        let resp = save_glider!("/gliders", duplicate, ctx.auth_cookie_user1());
        assert_eq!(resp.status(), Status::Conflict);
        assert_eq!(error_reason(resp), "Conflict");
        let resp = save_glider!("/gliders", duplicate, ctx.auth_cookie_user2());
        assert_eq!(resp.status(), Status::Created);

        // Editing a glider into a duplicate is a conflict, not a server error
        let gliders = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        let xi_21 = gliders.iter().find(|g| g.size.as_deref() == Some("21")).unwrap();
        let resp = save_glider!(
            format!("/gliders/{}", xi_21.id),
            r#"{"manufacturer": "Advance", "model": "Xi", "size": "21", "serialNumber": "XI-1234"}"#,
            ctx.auth_cookie_user1()
        );
        assert_eq!(resp.status(), Status::Conflict);
        assert_eq!(error_reason(resp), "Conflict");
        let unchanged = data::get_glider_by_id(&mut ctx.force_get_conn(), xi_21.id).unwrap();
        assert_eq!(unchanged.serial_number, None);

        // A free serial number works
        let resp = save_glider!(
            format!("/gliders/{}", xi_21.id),
            r#"{"manufacturer": "Advance", "model": "Xi", "size": "21", "serialNumber": "XI-5678"}"#,
            ctx.auth_cookie_user1()
        );
        assert_eq!(resp.status(), Status::NoContent);
    }

    #[test]
    fn add_glider_data() {
        let ctx = DbTestContext::new();
        let client = make_client();

        // No gliders
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g.len(), 0);

        macro_rules! add_glider {
            ($body:expr, $cookie:expr) => {
                client
                    .post("/gliders")
                    .header(ContentType::JSON)
                    .body($body)
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }

        // Add glider
        let resp = add_glider!(
            r#"{"manufacturer": "Ozone", "model": "Enzo 2", "since": "2019-02-03", "until": "2019-11-20", "source": "Flycenter", "cost": 3344, "comment": "Sold it to Peter."}"#,
            ctx.auth_cookie_user1()
        );
        assert_eq!(resp.status(), Status::Created);

        // Verify database
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].manufacturer, "Ozone");
        assert_eq!(g[0].model, "Enzo 2");
        assert_eq!(g[0].since, Some(civil::date(2019, 2, 3)));
        assert_eq!(g[0].until, Some(civil::date(2019, 11, 20)));
        assert_eq!(g[0].source, Some("Flycenter".into()));
        assert_eq!(g[0].cost, Some(3344));
        assert_eq!(g[0].comment, Some("Sold it to Peter.".into()));
    }

    #[test]
    fn add_and_edit_glider_details() {
        let ctx = DbTestContext::new();
        let client = make_client();

        // Add glider with all details, and empty or whitespace-only texts
        let resp = client
            .post("/gliders")
            .header(ContentType::JSON)
            .body(
                r#"{"manufacturer": "Advance", "model": "Iota DLS", "serialNumber": "IDLS-25-457",
                    "size": "25", "color": " ", "source": "", "comment": " \n", "certification": "ltf_1_2",
                    "weightRange": "75-95 kg", "yearOfManufacture": 2020, "priorFlights": 40, "priorHours": 25}"#,
            )
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Created);

        // Returned by the API, with the empty texts dropped
        let resp = client
            .get("/gliders")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        let glider = &gliders[0];
        assert_eq!(glider.serial_number.as_deref(), Some("IDLS-25-457"));
        assert_eq!(glider.size.as_deref(), Some("25"));
        assert_eq!(glider.color, None);
        assert_eq!(glider.source, None);
        assert_eq!(glider.comment, None);
        assert_eq!(glider.certification, Some(GliderCertification::Ltf1_2));
        assert_eq!(glider.weight_range.as_deref(), Some("75-95 kg"));
        assert_eq!(glider.year_of_manufacture, Some(2020));
        assert_eq!(glider.prior_flights, Some(40));
        assert_eq!(glider.prior_hours, Some(25));
        let id = glider.id;

        // Editing replaces all details, clearing omitted ones
        let resp = client
            .post(format!("/gliders/{id}"))
            .header(ContentType::JSON)
            .body(r#"{"manufacturer": "Advance", "model": "Iota DLS", "color": "Petrol", "certification": "en_b"}"#)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g[0].color, Some("Petrol".into()));
        assert_eq!(g[0].certification, Some(GliderCertification::EnB));
        assert_eq!(g[0].serial_number, None);
        assert_eq!(g[0].weight_range, None);
        assert_eq!(g[0].prior_hours, None);
    }

    #[test]
    fn add_and_edit_glider_cost_currency() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let post = |path: String, details: &str| {
            client
                .post(path)
                .header(ContentType::JSON)
                .body(format!(
                    r#"{{"manufacturer": "Ozone", "model": "Enzo 2", {details}}}"#
                ))
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch()
                .status()
        };
        let get_glider = || {
            let resp = client
                .get("/gliders")
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch();
            resp.into_json::<rocket::serde::json::Value>().unwrap()["gliders"][0].clone()
        };

        let status = post("/gliders".into(), r#""cost": 3344, "costCurrency": "CHF""#);
        assert_eq!(status, Status::Created);
        let glider = get_glider();
        assert_eq!(glider["cost"], 3344);
        assert_eq!(glider["costCurrency"], "CHF");

        // A cost without a currency is valid, the currency is unknown then
        let status = post(format!("/gliders/{}", glider["id"]), r#""cost": 3344"#);
        assert_eq!(status, Status::NoContent);
        let glider = get_glider();
        assert_eq!(glider["cost"], 3344);
        assert_eq!(glider.get("costCurrency"), None);
    }

    #[test]
    fn reject_invalid_glider_details() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let id = add_glider(&ctx);

        for details in [
            r#""cost": -1"#,
            r#""cost": 1, "costCurrency": "chf""#,
            r#""costCurrency": "CHF""#,
            r#""yearOfManufacture": 1899"#,
            r#""yearOfManufacture": 2101"#,
            r#""priorFlights": -1"#,
            r#""priorHours": -1"#,
        ] {
            let body = format!(r#"{{"manufacturer": "Gin", "model": "Bolero", {details}}}"#);
            let resp = client
                .post("/gliders")
                .header(ContentType::JSON)
                .body(&body)
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch();
            assert_eq!(resp.status(), Status::UnprocessableEntity, "add with {details}");
            let resp = client
                .post(format!("/gliders/{id}"))
                .header(ContentType::JSON)
                .body(&body)
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch();
            assert_eq!(resp.status(), Status::UnprocessableEntity, "edit with {details}");
        }

        // Unknown certifications are rejected while parsing
        let resp = client
            .post("/gliders")
            .header(ContentType::JSON)
            .body(r#"{"manufacturer": "Gin", "model": "Bolero", "certification": "load_test"}"#)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::UnprocessableEntity);

        // Nothing was added or changed
        let g = data::get_gliders_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].model, "Enzo 2");
    }

    #[test]
    fn get_gliders_with_stats() {
        let ctx = DbTestContext::new();
        let client = make_client();

        macro_rules! add_glider {
            ($body:expr, $cookie:expr) => {
                client
                    .post("/gliders")
                    .header(ContentType::JSON)
                    .body($body)
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }
        macro_rules! get_gliders {
            ($cookie:expr) => {
                client
                    .get("/gliders")
                    .private_cookie($cookie)
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }

        // No gliders
        let resp = get_gliders!(ctx.auth_cookie_user1());
        assert_eq!(resp.status(), Status::Ok);
        assert_eq!(resp.into_json::<ApiGliders>().unwrap().gliders.len(), 0);

        // Add gliders
        let resp = add_glider!(r#"{"manufacturer": "A", "model": "1"}"#, ctx.auth_cookie_user1());
        assert_eq!(resp.status(), Status::Created);

        // One glider, no flights
        let resp = get_gliders!(ctx.auth_cookie_user1());
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        assert_eq!(gliders.len(), 1);
        assert_eq!(gliders[0].manufacturer, "A");
        assert_eq!(gliders[0].model, "1");
        assert_eq!(gliders[0].stats.flights, 0);
        assert_eq!(gliders[0].stats.seconds, 0);
        assert!(gliders[0].stats.seconds_complete);

        // Add two flights with launch/landing time
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        let t1 = Timestamp::now() - Duration::from_secs(3600);
        for i in [0, 1] {
            data::create_flight(
                &mut ctx.force_get_conn(),
                &NewFlight {
                    user_id: ctx.testuser1.user.id,
                    glider_id: Some(gliders[0].id),
                    launch_date: Some(utc_date(t1 + Duration::from_secs(i * 600))),
                    launch_time: Some(t1 + Duration::from_secs(i * 600)),
                    landing_time: Some(t1 + Duration::from_secs(i * 600 + 400)),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        }
        let resp = get_gliders!(ctx.auth_cookie_user1());
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        assert_eq!(gliders.len(), 1);
        assert_eq!(gliders[0].stats.flights, 2);
        assert_eq!(gliders[0].stats.seconds, 800);
        assert!(gliders[0].stats.seconds_complete);

        // Add a flight without launch/landing time
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                glider_id: Some(gliders[0].id),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        let resp = get_gliders!(ctx.auth_cookie_user1());
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        assert_eq!(gliders.len(), 1);
        assert_eq!(gliders[0].stats.flights, 3);
        assert_eq!(gliders[0].stats.seconds, 800);
        assert!(!gliders[0].stats.seconds_complete);
    }

    /// Create a glider for test user 1 and return its ID.
    fn add_glider(ctx: &DbTestContext) -> i32 {
        data::create_glider(
            &mut ctx.force_get_conn(),
            NewGlider {
                user_id: ctx.testuser1.user.id,
                manufacturer: "Ozone".into(),
                model: "Enzo 2".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    #[allow(clippy::too_many_arguments)]
    fn add_inspection(
        ctx: &DbTestContext,
        glider_id: i32,
        event_type: GliderEventType,
        event_date: civil::Date,
        counts_for_next_inspection: bool,
        next_inspection_months: Option<i32>,
        next_inspection_hours: Option<i32>,
    ) -> i32 {
        data::create_glider_event(
            &mut ctx.force_get_conn(),
            &NewGliderEvent {
                glider_id,
                event_type,
                event_date,
                performed_by: None,
                cost: None,
                cost_currency: None,
                notes: None,
                flight_id: None,
                counts_for_next_inspection,
                next_inspection_months,
                next_inspection_hours,
            },
        )
        .unwrap()
        .id
    }

    fn assert_next_inspection(
        ctx: &DbTestContext,
        client: &Client,
        glider_id: i32,
        expected_date: Option<&str>,
        expected_hours: Option<i32>,
    ) -> ApiNextInspection {
        let resp = client
            .get("/gliders")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Ok);
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        let glider = gliders.iter().find(|glider| glider.id == glider_id).unwrap();
        let next = glider.next_inspection.clone().unwrap();
        assert_eq!(next.due_date.as_deref(), expected_date);
        assert_eq!(next.due_after_flight_hours, expected_hours);
        next
    }

    fn assert_no_next_inspection(ctx: &DbTestContext, client: &Client, glider_id: i32) {
        let resp = client
            .get("/gliders")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        let gliders = resp.into_json::<ApiGliders>().unwrap().gliders;
        let glider = gliders.iter().find(|glider| glider.id == glider_id).unwrap();
        assert!(glider.next_inspection.is_none());
    }

    #[test]
    fn next_inspection_uses_latest_qualifying_inspection() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx);

        // An official inspection sets the next inspection (month-end clamping:
        // 2024-02-29 + 24 months = 2026-02-28). A later unmarked professional
        // inspection and a self-inspection don't qualify and change nothing.
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2024, 2, 29),
            false,
            Some(24),
            Some(150),
        );
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::ProfessionalInspection,
            civil::date(2025, 1, 1),
            false,
            None,
            None,
        );
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::SelfInspection,
            civil::date(2025, 2, 1),
            false,
            None,
            None,
        );
        let next = assert_next_inspection(&ctx, &client, glider_id, Some("2026-02-28"), Some(150));
        assert_eq!(next.source.event_type, GliderEventType::OfficialInspection);
        assert_eq!(next.source.event_date, civil::date(2024, 2, 29));

        // A newer official inspection replaces it, including its flight hours
        // (none this time)
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2025, 6, 1),
            false,
            Some(30),
            None,
        );
        assert_next_inspection(&ctx, &client, glider_id, Some("2027-12-01"), None);

        // A professional inspection marked as qualifying replaces it as well
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::ProfessionalInspection,
            civil::date(2025, 7, 1),
            true,
            Some(18),
            Some(170),
        );
        let next = assert_next_inspection(&ctx, &client, glider_id, Some("2027-01-01"), Some(170));
        assert_eq!(next.source.event_type, GliderEventType::ProfessionalInspection);
        assert_eq!(next.source.event_date, civil::date(2025, 7, 1));

        // A newer unmarked professional inspection doesn't qualify: unchanged
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::ProfessionalInspection,
            civil::date(2025, 7, 15),
            false,
            None,
            None,
        );
        assert_next_inspection(&ctx, &client, glider_id, Some("2027-01-01"), Some(170));

        // A newer marked professional inspection without intervals clears the
        // reminder instead of inheriting the older one
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::ProfessionalInspection,
            civil::date(2025, 8, 1),
            true,
            None,
            None,
        );
        assert_no_next_inspection(&ctx, &client, glider_id);

        // An official inspection with intervals sets a reminder again ...
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2025, 9, 1),
            false,
            Some(12),
            None,
        );
        assert_next_inspection(&ctx, &client, glider_id, Some("2026-09-01"), None);

        // ... and a newer official inspection without intervals clears it
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2025, 10, 1),
            false,
            None,
            None,
        );
        assert_no_next_inspection(&ctx, &client, glider_id);
    }

    #[test]
    fn next_inspection_same_date_tie_breaker() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx);

        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2024, 5, 31),
            false,
            Some(12),
            None,
        );
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::ProfessionalInspection,
            civil::date(2024, 5, 31),
            true,
            Some(18),
            None,
        );

        assert_next_inspection(&ctx, &client, glider_id, Some("2025-11-30"), None);
    }

    /// Add a flight on the given day, lasting `minutes` if set, or without times otherwise.
    fn add_flight_on(ctx: &DbTestContext, glider_id: i32, day: Option<civil::Date>, minutes: Option<u64>) {
        let launch = day.map(|day| utc_datetime(day.year(), day.month(), day.day(), 12, 0, 0));
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id: ctx.testuser1.user.id,
                glider_id: Some(glider_id),
                launch_date: day,
                launch_time: launch.filter(|_| minutes.is_some()),
                landing_time: launch
                    .zip(minutes)
                    .map(|(launch, minutes)| launch + Duration::from_secs(minutes * 60)),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    }

    #[test]
    fn next_inspection_counts_flights_after_the_inspection() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx);
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2025, 3, 1),
            false,
            None,
            Some(150),
        );
        // Before and on the inspection date, or without date: not counted
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 2, 28)), Some(600));
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 3, 1)), Some(600));
        add_flight_on(&ctx, glider_id, None, None);
        // Without times before the inspection: doesn't make the flight time incomplete
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 2, 1)), None);
        // After the inspection: counted
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 3, 2)), Some(60));
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 6, 1)), Some(30));

        let next = assert_next_inspection(&ctx, &client, glider_id, None, Some(150));
        assert_eq!(next.flight_seconds_since_inspection, 90 * 60);
        assert!(next.flight_seconds_since_inspection_complete);

        // A flight without times after the inspection makes it incomplete
        add_flight_on(&ctx, glider_id, Some(civil::date(2025, 7, 1)), None);
        let next = assert_next_inspection(&ctx, &client, glider_id, None, Some(150));
        assert_eq!(next.flight_seconds_since_inspection, 90 * 60);
        assert!(!next.flight_seconds_since_inspection_complete);

        // A newer inspection starts counting again
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2025, 7, 1),
            false,
            None,
            Some(100),
        );
        let next = assert_next_inspection(&ctx, &client, glider_id, None, Some(100));
        assert_eq!(next.flight_seconds_since_inspection, 0);
        assert!(next.flight_seconds_since_inspection_complete);
    }

    #[test]
    fn glider_without_inspection_has_no_next_inspection() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx);
        assert_no_next_inspection(&ctx, &client, glider_id);
    }

    #[test]
    fn glider_delete_cascades_events() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx);
        add_inspection(
            &ctx,
            glider_id,
            GliderEventType::OfficialInspection,
            civil::date(2024, 2, 29),
            false,
            Some(24),
            Some(150),
        );

        let resp = client
            .delete(format!("/gliders/{glider_id}"))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        assert!(data::get_glider_events_for_glider(&mut ctx.force_get_conn(), glider_id).is_empty());
    }
}
