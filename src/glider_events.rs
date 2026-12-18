//! Glider maintenance and incident events.

use jiff::civil;
use rocket::{delete, error, get, http::Status, post, routes, serde::json::Json, Route};
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    data::{self, FlightReference},
    models::{Glider, GliderEvent, GliderEventType, NewGliderEvent},
    responders::ApiError,
};

/// Upper limit for the months until the next inspection (ten years).
///
/// Also enforced by a database constraint. Prevents typos from producing due
/// dates that cannot be represented.
const MAX_NEXT_INSPECTION_MONTHS: i32 = 120;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GliderEventCreateUpdateForm {
    event_type: GliderEventType,
    event_date: civil::Date,
    performed_by: Option<String>,
    cost: Option<i32>,
    notes: Option<String>,
    flight_id: Option<i32>,
    #[serde(default)]
    counts_for_next_inspection: bool,
    next_inspection_months: Option<i32>,
    next_inspection_hours: Option<i32>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiGliderEvent {
    id: i32,
    glider_id: i32,
    event_type: GliderEventType,
    event_date: civil::Date,
    #[serde(skip_serializing_if = "Option::is_none")]
    performed_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
    /// The linked flight
    #[serde(skip_serializing_if = "Option::is_none")]
    flight: Option<ApiFlightReference>,
    counts_for_next_inspection: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_inspection_months: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_inspection_hours: Option<i32>,
}

/// A short reference to a flight, enough to identify and link it.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApiFlightReference {
    id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_date: Option<civil::Date>,
}

impl From<FlightReference> for ApiFlightReference {
    fn from((id, number, launch_date): FlightReference) -> Self {
        Self {
            id,
            number,
            launch_date,
        }
    }
}

impl From<(GliderEvent, Option<FlightReference>)> for ApiGliderEvent {
    fn from((event, flight): (GliderEvent, Option<FlightReference>)) -> Self {
        Self {
            id: event.id,
            glider_id: event.glider_id,
            event_type: event.event_type,
            event_date: event.event_date,
            performed_by: event.performed_by,
            cost: event.cost,
            notes: event.notes,
            flight: flight.map(Into::into),
            counts_for_next_inspection: event.counts_for_next_inspection,
            next_inspection_months: event.next_inspection_months,
            next_inspection_hours: event.next_inspection_hours,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct ApiGliderEvents {
    events: Vec<ApiGliderEvent>,
}

#[derive(Serialize, Deserialize)]
pub struct ApiGliderFlights {
    flights: Vec<ApiFlightReference>,
}

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty())
}

fn validate_form(form: &GliderEventCreateUpdateForm) -> Result<(), Status> {
    if form.cost.is_some_and(|cost| cost < 0)
        || form
            .next_inspection_months
            .is_some_and(|months| !(1..=MAX_NEXT_INSPECTION_MONTHS).contains(&months))
        || form.next_inspection_hours.is_some_and(|hours| hours <= 0)
    {
        return Err(Status::UnprocessableEntity);
    }
    if form.counts_for_next_inspection && form.event_type != GliderEventType::ProfessionalInspection {
        return Err(Status::UnprocessableEntity);
    }
    if (form.next_inspection_months.is_some() || form.next_inspection_hours.is_some())
        && !form
            .event_type
            .qualifies_for_next_inspection(form.counts_for_next_inspection)
    {
        return Err(Status::UnprocessableEntity);
    }
    Ok(())
}

fn validate_flight_link(
    conn: &mut diesel::PgConnection,
    flight_id: Option<i32>,
    user_id: i32,
    glider_id: i32,
) -> Result<(), Status> {
    let Some(flight_id) = flight_id else {
        return Ok(());
    };
    let Some(flight) = data::get_flight_with_id(conn, flight_id) else {
        return Err(Status::UnprocessableEntity);
    };
    if flight.user_id != user_id {
        return Err(Status::Forbidden);
    }
    if flight.glider_id != Some(glider_id) {
        return Err(Status::UnprocessableEntity);
    }
    Ok(())
}

async fn get_owned_glider(database: &data::Database, user_id: i32, glider_id: i32) -> Result<Glider, Status> {
    let glider = database
        .run(move |db| data::get_glider_by_id(db, glider_id))
        .await
        .ok_or(Status::NotFound)?;
    if glider.user_id != user_id {
        return Err(Status::Forbidden);
    }
    Ok(glider)
}

async fn get_event_for_glider(
    database: &data::Database,
    glider_id: i32,
    event_id: i32,
) -> Result<GliderEvent, Status> {
    let event = database
        .run(move |db| data::get_glider_event_by_id(db, event_id))
        .await
        .ok_or(Status::NotFound)?;
    if event.glider_id != glider_id {
        return Err(Status::NotFound);
    }
    Ok(event)
}

#[get("/gliders/<glider_id>/events")]
pub async fn list(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
) -> Result<Json<ApiGliderEvents>, Status> {
    let user = user.into_inner();
    get_owned_glider(&database, user.id, glider_id).await?;
    let events = database
        .run(move |db| data::get_glider_events_with_flights_for_glider(db, glider_id))
        .await
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(Json(ApiGliderEvents { events }))
}

#[get("/gliders/<glider_id>/events", rank = 2)]
#[allow(unused_variables)]
pub fn list_nologin(glider_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/gliders/<glider_id>/events", data = "<data>")]
pub async fn add(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    data: Json<GliderEventCreateUpdateForm>,
) -> Result<Status, Status> {
    let user = user.into_inner();
    get_owned_glider(&database, user.id, glider_id).await?;
    let form = data.into_inner();
    validate_form(&form)?;
    let user_id = user.id;
    database
        .run(move |db| {
            validate_flight_link(db, form.flight_id, user_id, glider_id)?;
            data::create_glider_event(
                db,
                &NewGliderEvent {
                    glider_id,
                    event_type: form.event_type,
                    event_date: form.event_date,
                    performed_by: normalize_optional_text(form.performed_by),
                    cost: form.cost,
                    notes: normalize_optional_text(form.notes),
                    flight_id: form.flight_id,
                    counts_for_next_inspection: form.counts_for_next_inspection,
                    next_inspection_months: form.next_inspection_months,
                    next_inspection_hours: form.next_inspection_hours,
                },
            )
            .map_err(|e| {
                error!("Could not create glider event: {}", e);
                Status::InternalServerError
            })?;
            Ok(())
        })
        .await?;
    Ok(Status::Created)
}

#[post("/gliders/<glider_id>/events", rank = 2)]
#[allow(unused_variables)]
pub fn add_nologin(glider_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/gliders/<glider_id>/events/<event_id>", data = "<data>")]
pub async fn edit(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
    data: Json<GliderEventCreateUpdateForm>,
) -> Result<Status, Status> {
    let user = user.into_inner();
    get_owned_glider(&database, user.id, glider_id).await?;
    let mut event = get_event_for_glider(&database, glider_id, event_id).await?;
    let form = data.into_inner();
    validate_form(&form)?;
    // An unchanged link stays valid, even if the flight was moved to another
    // glider since it was linked
    let flight_link_changed = form.flight_id != event.flight_id;
    event.event_type = form.event_type;
    event.event_date = form.event_date;
    event.performed_by = normalize_optional_text(form.performed_by);
    event.cost = form.cost;
    event.notes = normalize_optional_text(form.notes);
    event.flight_id = form.flight_id;
    event.counts_for_next_inspection = form.counts_for_next_inspection;
    event.next_inspection_months = form.next_inspection_months;
    event.next_inspection_hours = form.next_inspection_hours;
    let user_id = user.id;
    database
        .run(move |db| {
            if flight_link_changed {
                validate_flight_link(db, event.flight_id, user_id, glider_id)?;
            }
            data::update_glider_event(db, &event).map_err(|e| {
                error!("Could not update glider event: {}", e);
                Status::InternalServerError
            })
        })
        .await?;
    Ok(Status::NoContent)
}

#[post("/gliders/<glider_id>/events/<event_id>", rank = 2)]
#[allow(unused_variables)]
pub fn edit_nologin(glider_id: i32, event_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

#[delete("/gliders/<glider_id>/events/<event_id>")]
pub async fn delete(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
) -> Result<Status, Status> {
    let user = user.into_inner();
    get_owned_glider(&database, user.id, glider_id).await?;
    get_event_for_glider(&database, glider_id, event_id).await?;
    database
        .run(move |db| data::delete_glider_event_by_id(db, event_id))
        .await
        .map_err(|e| {
            error!("Could not delete glider event: {}", e);
            Status::InternalServerError
        })?;
    Ok(Status::NoContent)
}

#[delete("/gliders/<glider_id>/events/<event_id>", rank = 2)]
#[allow(unused_variables)]
pub fn delete_nologin(glider_id: i32, event_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// List the flights of a glider, which can be linked to its events.
#[get("/gliders/<glider_id>/flights")]
pub async fn flights(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
) -> Result<Json<ApiGliderFlights>, Status> {
    let user = user.into_inner();
    get_owned_glider(&database, user.id, glider_id).await?;
    let flights = database
        .run(move |db| data::get_flight_references_for_glider(db, glider_id))
        .await
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(Json(ApiGliderFlights { flights }))
}

#[get("/gliders/<glider_id>/flights", rank = 2)]
#[allow(unused_variables)]
pub fn flights_nologin(glider_id: i32) -> ApiError {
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
        flights,
        flights_nologin,
    ]
}

#[cfg(test)]
mod tests {
    use jiff::civil;
    use rocket::{
        self,
        http::{ContentType, Status},
        local::blocking::{Client, LocalResponse},
    };

    use crate::{
        data,
        models::{NewFlight, NewGlider},
        test_utils::{make_test_config, DbTestContext},
    };

    use super::*;

    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", api_routes());
        Client::untracked(app).expect("valid rocket instance")
    }

    fn add_glider(ctx: &DbTestContext, user_id: i32) -> i32 {
        let mut conn = ctx.force_get_conn();
        let user = data::get_user(&mut conn, user_id).unwrap();
        let glider_count = data::get_gliders_for_user(&mut conn, &user).len();
        data::create_glider(
            &mut conn,
            NewGlider {
                user_id,
                manufacturer: "Ozone".into(),
                model: format!("Enzo {}", glider_count + 1),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    fn add_flight(ctx: &DbTestContext, user_id: i32, glider_id: i32) -> i32 {
        data::create_flight(
            &mut ctx.force_get_conn(),
            &NewFlight {
                user_id,
                glider_id: Some(glider_id),
                launch_date: Some(civil::date(2025, 3, 1)),
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .id
    }

    fn get_events(ctx: &DbTestContext, client: &Client, glider_id: i32) -> Vec<ApiGliderEvent> {
        let resp = client
            .get(format!("/gliders/{glider_id}/events"))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Ok);
        resp.into_json::<ApiGliderEvents>().unwrap().events
    }

    fn post_event<'a>(
        client: &'a Client,
        ctx: &DbTestContext,
        glider_id: i32,
        body: &str,
    ) -> LocalResponse<'a> {
        client
            .post(format!("/gliders/{glider_id}/events"))
            .header(ContentType::JSON)
            .body(body)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
    }

    fn add_event(client: &Client, ctx: &DbTestContext, glider_id: i32, body: &str) -> ApiGliderEvent {
        let resp = post_event(client, ctx, glider_id, body);
        assert_eq!(resp.status(), Status::Created);
        get_events(ctx, client, glider_id)
            .into_iter()
            .max_by_key(|event| event.id)
            .unwrap()
    }

    #[test]
    fn event_crud() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);

        let created = add_event(
            &client,
            &ctx,
            glider_id,
            &format!(
                r#"{{"eventType":"official_inspection","eventDate":"2024-02-29","performedBy":"Check Center","cost":250,"notes":"All good","flightId":{flight_id},"nextInspectionMonths":24,"nextInspectionHours":150}}"#
            ),
        );
        assert_eq!(created.glider_id, glider_id);
        assert_eq!(created.event_type, GliderEventType::OfficialInspection);
        assert_eq!(created.event_date, civil::date(2024, 2, 29));
        assert_eq!(created.performed_by.as_deref(), Some("Check Center"));
        assert_eq!(created.cost, Some(250));
        assert_eq!(created.notes.as_deref(), Some("All good"));
        assert_eq!(created.flight.as_ref().map(|flight| flight.id), Some(flight_id));
        assert!(!created.counts_for_next_inspection);
        assert_eq!(created.next_inspection_months, Some(24));
        assert_eq!(created.next_inspection_hours, Some(150));

        let second = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"repair","eventDate":"2026-01-01"}"#,
        );
        let third = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"other","eventDate":"2026-01-01"}"#,
        );
        let ids: Vec<i32> = get_events(&ctx, &client, glider_id)
            .into_iter()
            .map(|event| event.id)
            .collect();
        assert_eq!(ids, vec![third.id, second.id, created.id]);

        let resp = client
            .post(format!("/gliders/{glider_id}/events/{}", created.id))
            .header(ContentType::JSON)
            .body(format!(
                r#"{{"eventType":"professional_inspection","eventDate":"2025-05-01","performedBy":"Flight School","cost":175,"notes":"New notes","flightId":{flight_id},"countsForNextInspection":true,"nextInspectionMonths":18,"nextInspectionHours":180}}"#
            ))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        let updated = get_events(&ctx, &client, glider_id)
            .into_iter()
            .find(|event| event.id == created.id)
            .unwrap();
        assert_eq!(updated.event_type, GliderEventType::ProfessionalInspection);
        assert_eq!(updated.event_date, civil::date(2025, 5, 1));
        assert_eq!(updated.performed_by.as_deref(), Some("Flight School"));
        assert_eq!(updated.cost, Some(175));
        assert_eq!(updated.notes.as_deref(), Some("New notes"));
        assert!(updated.counts_for_next_inspection);
        assert_eq!(updated.next_inspection_months, Some(18));
        assert_eq!(updated.next_inspection_hours, Some(180));

        let resp = client
            .delete(format!("/gliders/{glider_id}/events/{}", created.id))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        assert_eq!(get_events(&ctx, &client, glider_id).len(), 2);
    }

    #[test]
    fn event_type_crud() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        for event_type in GliderEventType::ALL {
            let event_type_id = event_type.as_str();
            let event = add_event(
                &client,
                &ctx,
                glider_id,
                &format!(
                    r#"{{"eventType":"{event_type_id}","eventDate":"2025-03-01","performedBy":"Person","notes":"Details"}}"#
                ),
            );
            assert_eq!(event.event_type, event_type);
            assert!(!event.counts_for_next_inspection);
            assert_eq!(event.next_inspection_months, None);
            assert_eq!(event.next_inspection_hours, None);
        }
        assert_eq!(get_events(&ctx, &client, glider_id).len(), 6);
    }

    #[test]
    fn event_validation() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        let accepted = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","performedBy":"  ","notes":""}"#,
        );
        assert_eq!(accepted.performed_by, None);
        assert_eq!(accepted.notes, None);

        let accepted_professional = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"professional_inspection","eventDate":"2025-03-01","countsForNextInspection":true,"nextInspectionMonths":24,"nextInspectionHours":150}"#,
        );
        assert!(accepted_professional.counts_for_next_inspection);
        assert_eq!(accepted_professional.next_inspection_months, Some(24));
        assert_eq!(accepted_professional.next_inspection_hours, Some(150));

        let accepted_max_months = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":120}"#,
        );
        assert_eq!(accepted_max_months.next_inspection_months, Some(120));

        let mut invalid = vec![
            r#"{"eventType":"unknown","eventDate":"2025-03-01"}"#.to_owned(),
            r#"{"eventType":"repair","eventDate":"2025-03-01","cost":-1}"#.to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":0}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":-1}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":121}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionHours":0}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionHours":-1}"#
                .to_owned(),
            r#"{"eventType":"professional_inspection","eventDate":"2025-03-01","nextInspectionMonths":24}"#
                .to_owned(),
            r#"{"eventType":"professional_inspection","eventDate":"2025-03-01","nextInspectionHours":150}"#
                .to_owned(),
        ];
        for event_type in [
            "official_inspection",
            "self_inspection",
            "repair",
            "tree_landing",
            "other",
        ] {
            invalid.push(format!(
                r#"{{"eventType":"{event_type}","eventDate":"2025-03-01","countsForNextInspection":true}}"#
            ));
        }
        for event_type in ["self_inspection", "repair", "tree_landing", "other"] {
            for field in ["nextInspectionMonths", "nextInspectionHours"] {
                invalid.push(format!(
                    r#"{{"eventType":"{event_type}","eventDate":"2025-03-01","{field}":24}}"#
                ));
            }
        }

        for body in invalid {
            let resp = post_event(&client, &ctx, glider_id, &body);
            assert_eq!(resp.status(), Status::UnprocessableEntity, "{body}");
        }
        assert_eq!(get_events(&ctx, &client, glider_id).len(), 3);
    }

    #[test]
    fn database_rejects_more_than_120_months() {
        let ctx = DbTestContext::new();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let result = data::create_glider_event(
            &mut ctx.force_get_conn(),
            &NewGliderEvent {
                glider_id,
                event_type: GliderEventType::OfficialInspection,
                event_date: civil::date(2025, 3, 1),
                performed_by: None,
                cost: None,
                notes: None,
                flight_id: None,
                counts_for_next_inspection: false,
                next_inspection_months: Some(121),
                next_inspection_hours: None,
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn flight_link_validation() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let other_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let foreign_glider_id = add_glider(&ctx, ctx.testuser2.user.id);
        let own_flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let other_flight_id = add_flight(&ctx, ctx.testuser1.user.id, other_glider_id);
        let foreign_flight_id = add_flight(&ctx, ctx.testuser2.user.id, foreign_glider_id);

        let resp = post_event(
            &client,
            &ctx,
            glider_id,
            &format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{own_flight_id}}}"#),
        );
        assert_eq!(resp.status(), Status::Created);
        for (flight_id, expected_status) in [
            (999_999, Status::UnprocessableEntity),
            (other_flight_id, Status::UnprocessableEntity),
            (foreign_flight_id, Status::Forbidden),
        ] {
            let resp = post_event(
                &client,
                &ctx,
                glider_id,
                &format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id}}}"#),
            );
            assert_eq!(resp.status(), expected_status);
        }
    }

    #[test]
    fn ownership_checks() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let second_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"repair","eventDate":"2025-03-01"}"#,
        );

        for path in [format!("/gliders/{second_glider_id}/events/{}", event.id)] {
            let resp = client
                .post(path)
                .header(ContentType::JSON)
                .body(r#"{"eventType":"other","eventDate":"2025-04-01"}"#)
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch();
            assert_eq!(resp.status(), Status::NotFound);
        }

        let foreign_glider_id = add_glider(&ctx, ctx.testuser2.user.id);
        let foreign_event_id = data::create_glider_event(
            &mut ctx.force_get_conn(),
            &crate::models::NewGliderEvent {
                glider_id: foreign_glider_id,
                event_type: GliderEventType::Repair,
                event_date: civil::date(2025, 3, 1),
                performed_by: None,
                cost: None,
                notes: None,
                flight_id: None,
                counts_for_next_inspection: false,
                next_inspection_months: None,
                next_inspection_hours: None,
            },
        )
        .unwrap()
        .id;
        for path in [
            (format!("/gliders/{foreign_glider_id}/events"), "GET"),
            (format!("/gliders/{foreign_glider_id}/events"), "POST"),
            (
                format!("/gliders/{foreign_glider_id}/events/{foreign_event_id}"),
                "POST",
            ),
            (
                format!("/gliders/{foreign_glider_id}/events/{foreign_event_id}"),
                "DELETE",
            ),
        ] {
            let request = match path.1 {
                "GET" => client.get(path.0),
                "POST" => client
                    .post(path.0)
                    .header(ContentType::JSON)
                    .body(r#"{"eventType":"other","eventDate":"2025-04-01"}"#),
                "DELETE" => client.delete(path.0),
                _ => unreachable!(),
            };
            let resp = request
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch();
            assert_eq!(resp.status(), Status::Forbidden);
        }
        let foreign_event =
            data::get_glider_event_by_id(&mut ctx.force_get_conn(), foreign_event_id).unwrap();
        assert_eq!(foreign_event.event_type, GliderEventType::Repair);
        assert_eq!(get_events(&ctx, &client, glider_id).len(), 1);
    }

    #[test]
    fn flight_delete_preserves_event() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            &format!(
                r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id},"notes":"Bad landing"}}"#
            ),
        );
        let flight = data::get_flight_with_id(&mut ctx.force_get_conn(), flight_id).unwrap();
        data::delete_flight(&mut ctx.force_get_conn(), flight).unwrap();

        let event_after_delete = get_events(&ctx, &client, glider_id)
            .into_iter()
            .find(|candidate| candidate.id == event.id)
            .unwrap();
        assert_eq!(event_after_delete.flight, None);
        assert_eq!(event_after_delete.event_type, GliderEventType::TreeLanding);
        assert_eq!(event_after_delete.notes.as_deref(), Some("Bad landing"));
    }

    #[test]
    fn event_list_includes_linked_flight_reference() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let mut flight = data::get_flight_with_id(&mut ctx.force_get_conn(), flight_id).unwrap();
        flight.number = Some(7);
        data::update_flight(&mut ctx.force_get_conn(), &flight).unwrap();

        add_event(
            &client,
            &ctx,
            glider_id,
            &format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id}}}"#),
        );
        let resp = client
            .get(format!("/gliders/{glider_id}/events"))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        let body = resp.into_string().unwrap();
        assert!(
            body.contains(&format!(
                r#""flight":{{"id":{flight_id},"number":7,"launchDate":"2025-03-01"}}"#
            )),
            "{}",
            body
        );
    }

    #[test]
    fn unchanged_link_to_moved_flight_stays_valid() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let other_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let moved_later_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            &format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id}}}"#),
        );

        // Move both flights to another glider
        for id in [flight_id, moved_later_id] {
            let mut flight = data::get_flight_with_id(&mut ctx.force_get_conn(), id).unwrap();
            flight.glider_id = Some(other_glider_id);
            data::update_flight(&mut ctx.force_get_conn(), &flight).unwrap();
        }

        let edit = |flight_id: i32| {
            client
                .post(format!("/gliders/{glider_id}/events/{}", event.id))
                .header(ContentType::JSON)
                .body(format!(
                    r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id},"notes":"Edited"}}"#
                ))
                .private_cookie(ctx.auth_cookie_user1())
                .cookie(ctx.username_cookie())
                .dispatch()
                .status()
        };
        // Keeping the existing link works, linking another moved flight doesn't
        assert_eq!(edit(flight_id), Status::NoContent);
        assert_eq!(edit(moved_later_id), Status::UnprocessableEntity);
        let edited = get_events(&ctx, &client, glider_id).pop().unwrap();
        assert_eq!(edited.notes.as_deref(), Some("Edited"));
        assert_eq!(edited.flight.map(|flight| flight.id), Some(flight_id));
    }

    #[test]
    fn glider_flights_lists_only_flights_of_this_glider() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let other_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let foreign_glider_id = add_glider(&ctx, ctx.testuser2.user.id);
        let older_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let newer_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let mut newer = data::get_flight_with_id(&mut ctx.force_get_conn(), newer_id).unwrap();
        newer.launch_date = Some(civil::date(2025, 4, 1));
        data::update_flight(&mut ctx.force_get_conn(), &newer).unwrap();
        add_flight(&ctx, ctx.testuser1.user.id, other_glider_id);

        let resp = client
            .get(format!("/gliders/{glider_id}/flights"))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Ok);
        let ids: Vec<i32> = resp
            .into_json::<ApiGliderFlights>()
            .unwrap()
            .flights
            .into_iter()
            .map(|flight| flight.id)
            .collect();
        assert_eq!(ids, vec![newer_id, older_id]);

        let resp = client
            .get(format!("/gliders/{foreign_glider_id}/flights"))
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(resp.status(), Status::Forbidden);
    }

    #[test]
    fn unauthenticated_requests_return_401() {
        let client = make_client();
        for (method, path) in [
            ("GET", "/gliders/1/events"),
            ("POST", "/gliders/1/events"),
            ("POST", "/gliders/1/events/1"),
            ("DELETE", "/gliders/1/events/1"),
            ("GET", "/gliders/1/flights"),
        ] {
            let request = match method {
                "GET" => client.get(path),
                "POST" => client
                    .post(path)
                    .header(ContentType::JSON)
                    .body(r#"{"eventType":"other","eventDate":"2025-03-01"}"#),
                "DELETE" => client.delete(path),
                _ => unreachable!(),
            };
            assert_eq!(request.dispatch().status(), Status::Unauthorized);
        }
    }
}
