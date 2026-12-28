//! Glider maintenance and incident events.

use std::collections::HashMap;

use jiff::{civil, Span};
use rocket::{delete, error, get, http::Status, post, routes, serde::json::Json, Route};
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    currency::validate_cost_currency,
    data::{self, FlightReference},
    glider_event_documents::ApiGliderEventDocument,
    models::{GliderEvent, GliderEventType, NewGliderEvent},
    normalize_optional_text,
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
    cost_currency: Option<String>,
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
    cost_currency: Option<String>,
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
    /// The attached documents, ordered by ID
    documents: Vec<ApiGliderEventDocument>,
}

/// A short reference to a flight, enough to name and link it.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApiFlightReference {
    id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_date: Option<civil::Date>,
    /// Name of the launch location
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_at: Option<String>,
    /// Name of the landing location
    #[serde(skip_serializing_if = "Option::is_none")]
    landing_at: Option<String>,
}

impl From<FlightReference> for ApiFlightReference {
    fn from(flight: FlightReference) -> Self {
        Self {
            id: flight.id,
            number: flight.number,
            launch_date: flight.launch_date,
            launch_at: flight.launch_at,
            landing_at: flight.landing_at,
        }
    }
}

impl ApiGliderEvent {
    fn new(
        event: GliderEvent,
        flight: Option<FlightReference>,
        documents: Vec<ApiGliderEventDocument>,
    ) -> Self {
        Self {
            id: event.id,
            glider_id: event.glider_id,
            event_type: event.event_type,
            event_date: event.event_date,
            performed_by: event.performed_by,
            cost: event.cost,
            cost_currency: event.cost_currency,
            notes: event.notes,
            flight: flight.map(Into::into),
            counts_for_next_inspection: event.counts_for_next_inspection,
            next_inspection_months: event.next_inspection_months,
            next_inspection_hours: event.next_inspection_hours,
            documents,
        }
    }
}

/// The ID of a newly created resource.
#[derive(Serialize, Deserialize)]
pub struct ApiCreatedId {
    pub id: i32,
}

#[derive(Serialize, Deserialize)]
pub struct ApiGliderEvents {
    events: Vec<ApiGliderEvent>,
}

#[derive(Serialize, Deserialize)]
pub struct ApiGliderFlights {
    flights: Vec<ApiFlightReference>,
}

impl GliderEventCreateUpdateForm {
    /// The event values to store for this form, with normalized texts.
    fn into_new_event(self, glider_id: i32) -> NewGliderEvent {
        NewGliderEvent {
            glider_id,
            event_type: self.event_type,
            event_date: self.event_date,
            performed_by: normalize_optional_text(self.performed_by),
            cost: self.cost,
            cost_currency: self.cost_currency,
            notes: normalize_optional_text(self.notes),
            flight_id: self.flight_id,
            counts_for_next_inspection: self.counts_for_next_inspection,
            next_inspection_months: self.next_inspection_months,
            next_inspection_hours: self.next_inspection_hours,
        }
    }
}

/// Log why a request was rejected and return the status to respond with.
fn reject(status: Status, reason: &str) -> Status {
    log::info!("Rejected glider event request: {reason}");
    status
}

/// Check the values of a create or update form, independent of other records.
fn validate_form(form: &GliderEventCreateUpdateForm) -> Result<(), Status> {
    let invalid = |reason| Err(reject(Status::UnprocessableEntity, reason));

    // Value ranges
    if form.cost.is_some_and(|cost| cost < 0) {
        return invalid("negative cost");
    }
    if let Err(reason) = validate_cost_currency(form.cost, form.cost_currency.as_deref()) {
        return invalid(reason);
    }
    if form
        .next_inspection_months
        .is_some_and(|months| !(1..=MAX_NEXT_INSPECTION_MONTHS).contains(&months))
    {
        return invalid("months until next inspection out of range");
    }
    if form.next_inspection_hours.is_some_and(|hours| hours <= 0) {
        return invalid("flight hours until next inspection not positive");
    }
    // Checked after the range check, since large values make `Span` panic
    if let Some(months) = form.next_inspection_months {
        if form.event_date.checked_add(Span::new().months(months)).is_err() {
            return invalid("due date of next inspection after 9999-12-31");
        }
    }

    // Fields that only some event types have
    if !form.event_type.has_performer_and_cost()
        && (normalize_optional_text(form.performed_by.clone()).is_some() || form.cost.is_some())
    {
        return invalid("performer or cost for an event type without them");
    }
    if !form.event_type.can_link_flight() && form.flight_id.is_some() {
        return invalid("linked flight for an event type without flights");
    }

    // Next-inspection eligibility
    if form.counts_for_next_inspection && form.event_type != GliderEventType::ProfessionalInspection {
        return invalid("next-inspection mark on an event that is no professional inspection");
    }
    if (form.next_inspection_months.is_some() || form.next_inspection_hours.is_some())
        && !form
            .event_type
            .qualifies_for_next_inspection(form.counts_for_next_inspection)
    {
        return invalid("next-inspection intervals on a non-qualifying event");
    }

    Ok(())
}

/// Check that a linked flight (if any) belongs to the user and uses the glider.
fn validate_flight_link(
    conn: &mut diesel::PgConnection,
    flight_id: Option<i32>,
    user_id: i32,
    glider_id: i32,
) -> Result<(), Status> {
    // No link, nothing to check
    let Some(flight_id) = flight_id else {
        return Ok(());
    };

    // The flight must exist and belong to the user
    let Some(flight) = data::get_flight_with_id(conn, flight_id) else {
        return Err(reject(
            Status::UnprocessableEntity,
            "linked flight does not exist",
        ));
    };
    if flight.user_id != user_id {
        return Err(reject(Status::Forbidden, "linked flight belongs to another user"));
    }

    // ... and use this glider
    if flight.glider_id != Some(glider_id) {
        return Err(reject(
            Status::UnprocessableEntity,
            "linked flight uses another glider",
        ));
    }

    Ok(())
}

/// Check that the glider exists and belongs to the user.
pub async fn ensure_glider_owner(
    database: &data::Database,
    user_id: i32,
    glider_id: i32,
) -> Result<(), Status> {
    let glider = database
        .run(move |db| data::get_glider_by_id(db, glider_id))
        .await
        .ok_or(Status::NotFound)?;
    if glider.user_id != user_id {
        return Err(reject(Status::Forbidden, "glider belongs to another user"));
    }
    Ok(())
}

/// Load an event, which must belong to the glider. Returns 404 otherwise, so
/// that the ID of an event of another glider reveals nothing.
pub async fn get_event_for_glider(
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

/// The status for a failed write of an existing event: 404 if it was deleted
/// in the meantime, 500 otherwise.
fn event_write_error(error: diesel::result::Error, action: &str) -> Status {
    match error {
        diesel::result::Error::NotFound => Status::NotFound,
        error => {
            error!("Could not {action} glider event: {error}");
            Status::InternalServerError
        }
    }
}

/// List the events of a glider, newest first.
#[get("/gliders/<glider_id>/events")]
pub async fn list(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
) -> Result<Json<ApiGliderEvents>, Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;

    let (events, document_infos) = database
        .run(move |db| {
            (
                data::get_glider_events_with_flights_for_glider(db, glider_id),
                data::get_glider_event_document_infos_for_glider(db, glider_id),
            )
        })
        .await;

    // Group the documents by event, keeping them ordered by ID
    let mut documents_by_event: HashMap<i32, Vec<ApiGliderEventDocument>> = HashMap::new();
    for info in document_infos {
        documents_by_event
            .entry(info.glider_event_id)
            .or_default()
            .push(info.into());
    }

    let events = events
        .into_iter()
        .map(|(event, flight)| {
            let documents = documents_by_event.remove(&event.id).unwrap_or_default();
            ApiGliderEvent::new(event, flight, documents)
        })
        .collect();
    Ok(Json(ApiGliderEvents { events }))
}

#[get("/gliders/<glider_id>/events", rank = 2)]
#[allow(unused_variables)]
pub fn list_nologin(glider_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Add an event to a glider.
#[post("/gliders/<glider_id>/events", data = "<data>")]
pub async fn add(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    data: Json<GliderEventCreateUpdateForm>,
) -> Result<(Status, Json<ApiCreatedId>), Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;

    // Validate the form
    let form = data.into_inner();
    validate_form(&form)?;
    let new_event = form.into_new_event(glider_id);

    // Check the flight link and store the event in the same database call
    let user_id = user.id;
    let event = database
        .run(move |db| {
            validate_flight_link(db, new_event.flight_id, user_id, glider_id)?;
            data::create_glider_event(db, &new_event).map_err(|e| {
                error!("Could not create glider event: {}", e);
                Status::InternalServerError
            })
        })
        .await?;
    Ok((Status::Created, Json(ApiCreatedId { id: event.id })))
}

#[post("/gliders/<glider_id>/events", rank = 2)]
#[allow(unused_variables)]
pub fn add_nologin(glider_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Replace the values of an event of a glider.
#[post("/gliders/<glider_id>/events/<event_id>", data = "<data>")]
pub async fn edit(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
    data: Json<GliderEventCreateUpdateForm>,
) -> Result<Status, Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;
    let event = get_event_for_glider(&database, glider_id, event_id).await?;

    // Validate the form
    let form = data.into_inner();
    validate_form(&form)?;
    let changes = form.into_new_event(glider_id);

    // Check a new or changed flight link and store the changes in the same
    // database call. An unchanged link stays valid, even if the flight was
    // moved to another glider since it was linked.
    let flight_link_changed = changes.flight_id != event.flight_id;
    let user_id = user.id;
    database
        .run(move |db| {
            if flight_link_changed {
                validate_flight_link(db, changes.flight_id, user_id, glider_id)?;
            }
            data::update_glider_event(db, event.id, &changes).map_err(|e| event_write_error(e, "update"))
        })
        .await?;
    Ok(Status::NoContent)
}

#[post("/gliders/<glider_id>/events/<event_id>", rank = 2)]
#[allow(unused_variables)]
pub fn edit_nologin(glider_id: i32, event_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Delete an event of a glider.
#[delete("/gliders/<glider_id>/events/<event_id>")]
pub async fn delete(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
) -> Result<Status, Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;
    let event = get_event_for_glider(&database, glider_id, event_id).await?;

    database
        .run(move |db| data::delete_glider_event_by_id(db, event.id))
        .await
        .map_err(|e| event_write_error(e, "delete"))?;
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
    ensure_glider_owner(&database, user.id, glider_id).await?;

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
        http::{ContentType, Method, Status},
        local::blocking::{Client, LocalRequest, LocalResponse},
    };

    use crate::{
        data,
        models::{NewFlight, NewGlider, NewLocation},
        test_utils::{make_test_config, DbTestContext},
    };

    use super::*;

    /// A valid form, for requests that should fail before validation.
    const ANY_EVENT: &str = r#"{"eventType":"other","eventDate":"2025-03-01"}"#;

    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", api_routes());
        Client::untracked(app).expect("valid rocket instance")
    }

    /// Add a glider with a unique model name.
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

    /// Add a flight on 2025-03-01.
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

    /// An event with only the required values, to adjust with struct update syntax.
    fn new_event(glider_id: i32, event_type: GliderEventType) -> NewGliderEvent {
        NewGliderEvent {
            glider_id,
            event_type,
            event_date: civil::date(2025, 3, 1),
            performed_by: None,
            cost: None,
            cost_currency: None,
            notes: None,
            flight_id: None,
            counts_for_next_inspection: false,
            next_inspection_months: None,
            next_inspection_hours: None,
        }
    }

    /// A request as user 1, with the body only sent for POST requests.
    fn request<'a>(
        client: &'a Client,
        ctx: &DbTestContext,
        method: Method,
        path: String,
        body: &str,
    ) -> LocalRequest<'a> {
        let request = client
            .req(method, path)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie());
        match method {
            Method::Post => request.header(ContentType::JSON).body(body),
            _ => request,
        }
    }

    fn get<'a>(client: &'a Client, ctx: &DbTestContext, path: String) -> LocalResponse<'a> {
        request(client, ctx, Method::Get, path, "").dispatch()
    }

    /// The events of a glider, newest first.
    fn get_events(client: &Client, ctx: &DbTestContext, glider_id: i32) -> Vec<ApiGliderEvent> {
        let resp = get(client, ctx, format!("/gliders/{glider_id}/events"));
        assert_eq!(resp.status(), Status::Ok);
        resp.into_json::<ApiGliderEvents>().unwrap().events
    }

    fn get_event(client: &Client, ctx: &DbTestContext, glider_id: i32, event_id: i32) -> ApiGliderEvent {
        get_events(client, ctx, glider_id)
            .into_iter()
            .find(|event| event.id == event_id)
            .unwrap()
    }

    fn post_event(client: &Client, ctx: &DbTestContext, glider_id: i32, body: &str) -> Status {
        let path = format!("/gliders/{glider_id}/events");
        request(client, ctx, Method::Post, path, body).dispatch().status()
    }

    fn edit_event(client: &Client, ctx: &DbTestContext, glider_id: i32, event_id: i32, body: &str) -> Status {
        let path = format!("/gliders/{glider_id}/events/{event_id}");
        request(client, ctx, Method::Post, path, body).dispatch().status()
    }

    /// Add an event through the API and return it as listed.
    fn add_event(client: &Client, ctx: &DbTestContext, glider_id: i32, body: &str) -> ApiGliderEvent {
        let path = format!("/gliders/{glider_id}/events");
        let response = request(client, ctx, Method::Post, path, body).dispatch();
        assert_eq!(response.status(), Status::Created, "{body}");
        let created: ApiCreatedId = response.into_json().expect("created ID body");
        get_event(client, ctx, glider_id, created.id)
    }

    #[test]
    fn event_create_returns_id() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        let path = format!("/gliders/{glider_id}/events");
        let response = request(&client, &ctx, Method::Post, path, ANY_EVENT).dispatch();
        assert_eq!(response.status(), Status::Created);
        let created: ApiCreatedId = response.into_json().expect("created ID body");

        let events = get_events(&client, &ctx, glider_id);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, created.id);
    }

    #[test]
    fn event_crud() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        // Create an event with all values
        let created = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2024-02-29","performedBy":"Check Center","cost":250,"notes":"All good","nextInspectionMonths":24,"nextInspectionHours":150}"#,
        );
        assert_eq!(created.glider_id, glider_id);
        assert_eq!(created.event_type, GliderEventType::OfficialInspection);
        assert_eq!(created.event_date, civil::date(2024, 2, 29));
        assert_eq!(created.performed_by.as_deref(), Some("Check Center"));
        assert_eq!(created.cost, Some(250));
        assert_eq!(created.notes.as_deref(), Some("All good"));
        assert_eq!(created.flight, None);
        assert!(!created.counts_for_next_inspection);
        assert_eq!(created.next_inspection_months, Some(24));
        assert_eq!(created.next_inspection_hours, Some(150));

        // Events are listed newest first, by date and then by creation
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
        let ids: Vec<i32> = get_events(&client, &ctx, glider_id)
            .into_iter()
            .map(|event| event.id)
            .collect();
        assert_eq!(ids, vec![third.id, second.id, created.id]);

        // Update replaces all values
        let status = edit_event(
            &client,
            &ctx,
            glider_id,
            created.id,
            r#"{"eventType":"professional_inspection","eventDate":"2025-05-01","performedBy":"Flight School","cost":175,"countsForNextInspection":true,"nextInspectionMonths":18}"#,
        );
        assert_eq!(status, Status::NoContent);
        let updated = get_event(&client, &ctx, glider_id, created.id);
        assert_eq!(updated.event_type, GliderEventType::ProfessionalInspection);
        assert_eq!(updated.event_date, civil::date(2025, 5, 1));
        assert_eq!(updated.performed_by.as_deref(), Some("Flight School"));
        assert_eq!(updated.cost, Some(175));
        assert_eq!(updated.notes, None);
        assert!(updated.counts_for_next_inspection);
        assert_eq!(updated.next_inspection_months, Some(18));
        assert_eq!(updated.next_inspection_hours, None);

        // Delete
        let path = format!("/gliders/{glider_id}/events/{}", created.id);
        let resp = request(&client, &ctx, Method::Delete, path, "").dispatch();
        assert_eq!(resp.status(), Status::NoContent);
        assert_eq!(get_events(&client, &ctx, glider_id).len(), 2);
    }

    #[test]
    fn event_cost_currency() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        let event = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"repair","eventDate":"2025-03-01","cost":80,"costCurrency":"EUR"}"#,
        );
        assert_eq!(event.cost, Some(80));
        assert_eq!(event.cost_currency.as_deref(), Some("EUR"));

        // A cost without a currency is valid, the currency is unknown then
        let status = edit_event(
            &client,
            &ctx,
            glider_id,
            event.id,
            r#"{"eventType":"repair","eventDate":"2025-03-01","cost":80}"#,
        );
        assert_eq!(status, Status::NoContent);
        let event = get_event(&client, &ctx, glider_id, event.id);
        assert_eq!(event.cost, Some(80));
        assert_eq!(event.cost_currency, None);
    }

    #[test]
    fn event_validation() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        // Blank texts are stored as no text
        let blank = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","performedBy":"  ","notes":""}"#,
        );
        assert_eq!(blank.performed_by, None);
        assert_eq!(blank.notes, None);

        // Limits of the valid values
        add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","cost":0,"nextInspectionMonths":120,"nextInspectionHours":1}"#,
        );
        add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":1}"#,
        );

        let mut invalid = vec![
            // Unknown event type
            r#"{"eventType":"unknown","eventDate":"2025-03-01"}"#.to_owned(),
            // Out of range values
            r#"{"eventType":"repair","eventDate":"2025-03-01","cost":-1}"#.to_owned(),
            // Malformed currency, or a currency without a cost
            r#"{"eventType":"repair","eventDate":"2025-03-01","cost":1,"costCurrency":"chf"}"#.to_owned(),
            r#"{"eventType":"repair","eventDate":"2025-03-01","costCurrency":"CHF"}"#.to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":0}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":121}"#
                .to_owned(),
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionHours":0}"#
                .to_owned(),
            // Intervals of a professional inspection that does not count
            r#"{"eventType":"professional_inspection","eventDate":"2025-03-01","nextInspectionMonths":24}"#
                .to_owned(),
            r#"{"eventType":"professional_inspection","eventDate":"2025-03-01","nextInspectionHours":150}"#
                .to_owned(),
        ];
        for event_type in GliderEventType::ALL {
            let id = event_type.as_str();
            // Only professional inspections can be marked as counting
            if event_type != GliderEventType::ProfessionalInspection {
                invalid.push(format!(
                    r#"{{"eventType":"{id}","eventDate":"2025-03-01","countsForNextInspection":true}}"#
                ));
            }
            // Only inspections can set intervals
            if !matches!(
                event_type,
                GliderEventType::OfficialInspection | GliderEventType::ProfessionalInspection
            ) {
                for field in ["nextInspectionMonths", "nextInspectionHours"] {
                    invalid.push(format!(
                        r#"{{"eventType":"{id}","eventDate":"2025-03-01","{field}":24}}"#
                    ));
                }
            }
        }
        for body in invalid {
            assert_eq!(
                post_event(&client, &ctx, glider_id, &body),
                Status::UnprocessableEntity,
                "{body}"
            );
        }
        assert_eq!(get_events(&client, &ctx, glider_id).len(), 3);
    }

    #[test]
    fn fields_depend_on_event_type() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);

        for event_type in GliderEventType::ALL {
            // Performer and cost only for checks by others, repairs and other events
            let has_performer_and_cost = matches!(
                event_type,
                GliderEventType::OfficialInspection
                    | GliderEventType::ProfessionalInspection
                    | GliderEventType::Repair
                    | GliderEventType::Other
            );
            assert_eq!(event_type.has_performer_and_cost(), has_performer_and_cost);

            // Linked flights only for incidents
            let can_link_flight = matches!(
                event_type,
                GliderEventType::TreeLanding | GliderEventType::OtherIncident
            );
            assert_eq!(event_type.can_link_flight(), can_link_flight);

            // The API accepts exactly these fields
            let id = event_type.as_str();
            for (field, allowed) in [
                (r#""performedBy":"Someone""#.to_owned(), has_performer_and_cost),
                (r#""cost":0"#.to_owned(), has_performer_and_cost),
                (format!(r#""flightId":{flight_id}"#), can_link_flight),
                // A blank performer is no performer
                (r#""performedBy":"  ""#.to_owned(), true),
            ] {
                let body = format!(r#"{{"eventType":"{id}","eventDate":"2025-03-01",{field}}}"#);
                let expected = if allowed {
                    Status::Created
                } else {
                    Status::UnprocessableEntity
                };
                assert_eq!(post_event(&client, &ctx, glider_id, &body), expected, "{body}");
            }
        }

        // Every event type can be stored and listed
        let events = get_events(&client, &ctx, glider_id);
        for event_type in GliderEventType::ALL {
            assert!(events.iter().any(|event| event.event_type == event_type));
        }
    }

    #[test]
    fn database_enforces_constraints() {
        let ctx = DbTestContext::new();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);

        for event in [
            // Cost for event types without cost
            NewGliderEvent {
                cost: Some(10),
                ..new_event(glider_id, GliderEventType::SelfInspection)
            },
            NewGliderEvent {
                cost: Some(10),
                ..new_event(glider_id, GliderEventType::TreeLanding)
            },
            // Linked flight for an event type without flights
            NewGliderEvent {
                flight_id: Some(flight_id),
                ..new_event(glider_id, GliderEventType::Repair)
            },
            // Too many months until the next inspection
            NewGliderEvent {
                next_inspection_months: Some(MAX_NEXT_INSPECTION_MONTHS + 1),
                ..new_event(glider_id, GliderEventType::OfficialInspection)
            },
        ] {
            let result = data::create_glider_event(&mut ctx.force_get_conn(), &event);
            assert!(result.is_err(), "{:?}", event.event_type);
        }
    }

    #[test]
    fn due_date_must_be_representable() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);

        // 9999-12-31 + 1 month would be in the year 10000
        let status = post_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"9999-12-31","nextInspectionMonths":1}"#,
        );
        assert_eq!(status, Status::UnprocessableEntity);

        // Month-end clamping still works at the end of the range
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"official_inspection","eventDate":"9999-10-31","nextInspectionMonths":1}"#,
        );
        let gliders = data::get_gliders_with_stats_for_user(&mut ctx.force_get_conn(), &ctx.testuser1.user);
        assert_eq!(
            gliders[0].next_inspection_due_date,
            Some(civil::date(9999, 11, 30))
        );

        // Months far outside the allowed range are rejected without panicking
        let status = edit_event(
            &client,
            &ctx,
            glider_id,
            event.id,
            r#"{"eventType":"official_inspection","eventDate":"2025-03-01","nextInspectionMonths":2147483647}"#,
        );
        assert_eq!(status, Status::UnprocessableEntity);
    }

    #[test]
    fn writing_a_deleted_event_fails_with_not_found() {
        let ctx = DbTestContext::new();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let mut conn = ctx.force_get_conn();
        let event = new_event(glider_id, GliderEventType::Repair);
        let id = data::create_glider_event(&mut conn, &event).unwrap().id;
        data::delete_glider_event_by_id(&mut conn, id).unwrap();

        // As if another request deleted the event after the handler loaded it
        assert_eq!(
            data::update_glider_event(&mut conn, id, &event),
            Err(diesel::result::Error::NotFound)
        );
        assert_eq!(
            data::delete_glider_event_by_id(&mut conn, id),
            Err(diesel::result::Error::NotFound)
        );
    }

    #[test]
    fn flight_link_validation() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let other_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let foreign_glider_id = add_glider(&ctx, ctx.testuser2.user.id);

        for (flight_id, expected_status) in [
            (
                add_flight(&ctx, ctx.testuser1.user.id, glider_id),
                Status::Created,
            ),
            (999_999, Status::UnprocessableEntity),
            (
                add_flight(&ctx, ctx.testuser1.user.id, other_glider_id),
                Status::UnprocessableEntity,
            ),
            (
                add_flight(&ctx, ctx.testuser2.user.id, foreign_glider_id),
                Status::Forbidden,
            ),
        ] {
            let body =
                format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id}}}"#);
            assert_eq!(
                post_event(&client, &ctx, glider_id, &body),
                expected_status,
                "{body}"
            );
        }
    }

    #[test]
    fn ownership_checks() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let second_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let foreign_glider_id = add_glider(&ctx, ctx.testuser2.user.id);
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            r#"{"eventType":"repair","eventDate":"2025-03-01"}"#,
        );
        let foreign_event = data::create_glider_event(
            &mut ctx.force_get_conn(),
            &new_event(foreign_glider_id, GliderEventType::Repair),
        )
        .unwrap();

        // An event can only be changed through its own glider
        for method in [Method::Post, Method::Delete] {
            let path = format!("/gliders/{second_glider_id}/events/{}", event.id);
            let resp = request(&client, &ctx, method, path, ANY_EVENT).dispatch();
            assert_eq!(resp.status(), Status::NotFound, "{method}");
        }

        // Events of gliders of other users are inaccessible
        for (method, path) in [
            (Method::Get, format!("/gliders/{foreign_glider_id}/events")),
            (Method::Post, format!("/gliders/{foreign_glider_id}/events")),
            (
                Method::Post,
                format!("/gliders/{foreign_glider_id}/events/{}", foreign_event.id),
            ),
            (
                Method::Delete,
                format!("/gliders/{foreign_glider_id}/events/{}", foreign_event.id),
            ),
        ] {
            let resp = request(&client, &ctx, method, path.clone(), ANY_EVENT).dispatch();
            assert_eq!(resp.status(), Status::Forbidden, "{method} {path}");
        }

        // Nothing was changed
        assert_eq!(get_events(&client, &ctx, glider_id).len(), 1);
        assert_eq!(get_events(&client, &ctx, second_glider_id).len(), 0);
        let stored = data::get_glider_event_by_id(&mut ctx.force_get_conn(), foreign_event.id).unwrap();
        assert_eq!(stored, foreign_event);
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

        // Only the link is removed
        let event_after_delete = get_event(&client, &ctx, glider_id, event.id);
        assert_eq!(event_after_delete.flight, None);
        assert_eq!(event_after_delete.event_type, GliderEventType::TreeLanding);
        assert_eq!(event_after_delete.notes.as_deref(), Some("Bad landing"));
    }

    #[test]
    fn events_and_glider_flights_include_flight_references() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let flight_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);

        // Give the flight a number and locations
        let add_location = |name: &str| {
            data::create_location(
                &mut ctx.force_get_conn(),
                NewLocation {
                    name: name.into(),
                    country: "CH".into(),
                    elevation: 1000,
                    user_id: ctx.testuser1.user.id,
                    geog: None,
                },
            )
            .id
        };
        let mut flight = data::get_flight_with_id(&mut ctx.force_get_conn(), flight_id).unwrap();
        flight.number = Some(7);
        flight.launch_at = Some(add_location("Niesen"));
        flight.landing_at = Some(add_location("Mülenen"));
        data::update_flight(&mut ctx.force_get_conn(), &flight).unwrap();
        let expected = || ApiFlightReference {
            id: flight_id,
            number: Some(7),
            launch_date: Some(civil::date(2025, 3, 1)),
            launch_at: Some("Niesen".into()),
            landing_at: Some("Mülenen".into()),
        };

        // Linked from an event
        let event = add_event(
            &client,
            &ctx,
            glider_id,
            &format!(r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id}}}"#),
        );
        assert_eq!(event.flight, Some(expected()));

        // Listed as a flight of the glider
        let resp = get(&client, &ctx, format!("/gliders/{glider_id}/flights"));
        assert_eq!(
            resp.into_json::<ApiGliderFlights>().unwrap().flights,
            vec![expected()]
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

        // Keeping the existing link works, linking another moved flight doesn't
        let edit = |flight_id: i32| {
            let body = format!(
                r#"{{"eventType":"tree_landing","eventDate":"2025-03-01","flightId":{flight_id},"notes":"Edited"}}"#
            );
            edit_event(&client, &ctx, glider_id, event.id, &body)
        };
        assert_eq!(edit(flight_id), Status::NoContent);
        assert_eq!(edit(moved_later_id), Status::UnprocessableEntity);
        let edited = get_event(&client, &ctx, glider_id, event.id);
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

        // Two flights of this glider, the second one launched later
        let older_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let newer_id = add_flight(&ctx, ctx.testuser1.user.id, glider_id);
        let mut newer = data::get_flight_with_id(&mut ctx.force_get_conn(), newer_id).unwrap();
        newer.launch_date = Some(civil::date(2025, 4, 1));
        data::update_flight(&mut ctx.force_get_conn(), &newer).unwrap();
        add_flight(&ctx, ctx.testuser1.user.id, other_glider_id);

        // Listed newest first
        let resp = get(&client, &ctx, format!("/gliders/{glider_id}/flights"));
        assert_eq!(resp.status(), Status::Ok);
        let ids: Vec<i32> = resp
            .into_json::<ApiGliderFlights>()
            .unwrap()
            .flights
            .into_iter()
            .map(|flight| flight.id)
            .collect();
        assert_eq!(ids, vec![newer_id, older_id]);

        // Flights of gliders of other users are inaccessible
        let resp = get(&client, &ctx, format!("/gliders/{foreign_glider_id}/flights"));
        assert_eq!(resp.status(), Status::Forbidden);
    }

    #[test]
    fn unauthenticated_requests_return_401() {
        let client = make_client();
        for (method, path) in [
            (Method::Get, "/gliders/1/events"),
            (Method::Post, "/gliders/1/events"),
            (Method::Post, "/gliders/1/events/1"),
            (Method::Delete, "/gliders/1/events/1"),
            (Method::Get, "/gliders/1/flights"),
        ] {
            let resp = client
                .req(method, path)
                .header(ContentType::JSON)
                .body(ANY_EVENT)
                .dispatch();
            assert_eq!(resp.status(), Status::Unauthorized, "{method} {path}");
        }
    }
}
