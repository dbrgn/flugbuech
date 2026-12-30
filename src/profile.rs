//! Profile views.

use diesel::{result::Error as DieselError, Connection};
use jiff::Timestamp;
use log::error;
use rocket::{get, http::Status, post, routes, serde::json::Json, Route};
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    currency::validate_currency,
    data,
    responders::{ApiError, RocketError},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiProfile {
    username: String,
    email: String,
    signed_up: Timestamp,
    news_opt_in: bool,
    /// Currency to preselect when entering costs
    #[serde(skip_serializing_if = "Option::is_none")]
    default_currency: Option<String>,
    /// Number of glider and event costs with an unknown currency
    costs_without_currency: i64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiProfileUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    news_opt_in: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_currency: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct ApiSetMissingCostCurrencies {
    currency: String,
}

type ErrorResponse = (Status, Json<RocketError>);

/// Response for a request with invalid values.
fn invalid(reason: &'static str) -> ErrorResponse {
    log::info!("Rejected profile request: {reason}");
    RocketError::new(Status::UnprocessableEntity, "UnprocessableEntity", reason)
}

/// Response for a failed database query.
fn database_error(error: DieselError, action: &str) -> ErrorResponse {
    error!("Could not {action}: {error}");
    RocketError::new(
        Status::InternalServerError,
        "InternalServerError",
        format!("Could not {action}"),
    )
}

#[get("/profile")]
pub async fn get(database: data::Database, user: auth::AuthUser) -> Result<Json<ApiProfile>, ErrorResponse> {
    let user = user.into_inner();
    let costs_without_currency = database
        .run({
            let user = user.clone();
            move |db| data::count_costs_without_currency(db, &user)
        })
        .await
        .map_err(|e| database_error(e, "count costs without currency"))?;
    Ok(Json(ApiProfile {
        username: user.username,
        email: user.email,
        signed_up: user.signed_up,
        news_opt_in: user.news_opt_in,
        default_currency: user.default_currency,
        costs_without_currency,
    }))
}

#[get("/profile", rank = 2)]
pub fn get_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

#[post("/profile", data = "<data>")]
pub async fn edit(
    database: data::Database,
    user: auth::AuthUser,
    data: Json<ApiProfileUpdate>,
) -> Result<Status, ErrorResponse> {
    let user = user.into_inner();
    let update = data.into_inner();
    if let Some(currency) = &update.default_currency {
        validate_currency(currency).map_err(invalid)?;
    }

    database
        .run(move |db| {
            db.transaction(|db| {
                if let Some(news_opt_in) = update.news_opt_in {
                    data::update_news_opt_in(db, &user, news_opt_in)?;
                }
                if let Some(currency) = &update.default_currency {
                    data::update_default_currency(db, &user, currency)?;
                }
                Ok(())
            })
        })
        .await
        .map_err(|e| database_error(e, "update profile"))?;
    Ok(Status::NoContent)
}

#[post("/profile", rank = 2)]
#[allow(unused_variables)]
pub fn edit_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

/// Set the currency of all costs of the user that don't have one yet.
#[post("/profile/set-missing-cost-currencies", data = "<data>")]
pub async fn set_missing_cost_currencies(
    database: data::Database,
    user: auth::AuthUser,
    data: Json<ApiSetMissingCostCurrencies>,
) -> Result<Status, ErrorResponse> {
    let user = user.into_inner();
    let currency = data.into_inner().currency;
    validate_currency(&currency).map_err(invalid)?;

    database
        .run(move |db| data::set_missing_cost_currencies(db, &user, &currency))
        .await
        .map_err(|e| database_error(e, "set missing cost currencies"))?;
    Ok(Status::NoContent)
}

#[post("/profile/set-missing-cost-currencies", rank = 2)]
pub fn set_missing_cost_currencies_nologin() -> ApiError {
    ApiError::MissingAuthentication
}

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![
        get,
        get_nologin,
        edit,
        edit_nologin,
        set_missing_cost_currencies,
        set_missing_cost_currencies_nologin,
    ]
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use diesel::PgConnection;
    use jiff::civil;
    use rocket::{
        self,
        http::{ContentType, Status},
        local::blocking::Client,
        serde::json,
    };

    use crate::{
        data,
        models::{GliderEventType, NewGlider, NewGliderEvent},
        test_utils::{make_test_config, DbTestContext},
    };

    use super::*;

    /// Create a new test client with cookie tracking.
    fn make_api_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", api_routes());
        Client::tracked(app).expect("valid rocket instance")
    }

    #[test]
    fn update_news_opt_in() {
        let ctx = DbTestContext::new();
        let client = make_api_client();

        /// Helper function: Assert news opt-in state
        fn assert_news_opt_in(conn_mutex: &Mutex<PgConnection>, user_id: i32, opted_in: bool) {
            let mut conn = conn_mutex.lock().unwrap();
            let user = data::get_user(&mut conn, user_id).expect("User not found");
            assert_eq!(user.news_opt_in, opted_in);
        }

        /// Helper macro: Send request
        macro_rules! update_profile_news_opt_in {
            ($opt_in:expr) => {
                client
                    .post("/profile")
                    .header(ContentType::JSON)
                    .body(
                        json::to_string(&ApiProfileUpdate {
                            news_opt_in: Some($opt_in),
                            default_currency: None,
                        })
                        .unwrap(),
                    )
                    .private_cookie(ctx.auth_cookie_user1())
                    .cookie(ctx.username_cookie())
                    .dispatch()
            };
        }

        // Initially, not opted in to news
        assert_news_opt_in(&ctx.conn, ctx.testuser1.user.id, false);

        // Opt in
        let resp1 = update_profile_news_opt_in!(true);
        assert_eq!(resp1.status(), Status::NoContent);
        assert_news_opt_in(&ctx.conn, ctx.testuser1.user.id, true);

        // Opt out again
        let resp2 = update_profile_news_opt_in!(false);
        assert_eq!(resp2.status(), Status::NoContent);
        assert_news_opt_in(&ctx.conn, ctx.testuser1.user.id, false);

        // Change is idempotent
        let resp3 = update_profile_news_opt_in!(false);
        assert_eq!(resp3.status(), Status::NoContent);
        assert_news_opt_in(&ctx.conn, ctx.testuser1.user.id, false);
    }

    /// Send a request as user 1 and return the status.
    fn post(client: &Client, ctx: &DbTestContext, path: &str, body: &str) -> Status {
        client
            .post(path.to_owned())
            .header(ContentType::JSON)
            .body(body)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
            .status()
    }

    /// Get the profile of user 1.
    fn get_profile(client: &Client, ctx: &DbTestContext) -> json::Value {
        client
            .get("/profile")
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
            .into_json()
            .expect("profile body")
    }

    #[test]
    fn update_default_currency() {
        let ctx = DbTestContext::new();
        let client = make_api_client();

        // Initially, there is no default currency
        assert_eq!(get_profile(&client, &ctx).get("defaultCurrency"), None);

        let status = post(&client, &ctx, "/profile", r#"{"defaultCurrency": "CHF"}"#);
        assert_eq!(status, Status::NoContent);
        assert_eq!(get_profile(&client, &ctx)["defaultCurrency"], "CHF");

        // Updating something else keeps it
        let status = post(&client, &ctx, "/profile", r#"{"newsOptIn": true}"#);
        assert_eq!(status, Status::NoContent);
        let profile = get_profile(&client, &ctx);
        assert_eq!(profile["defaultCurrency"], "CHF");
        assert_eq!(profile["newsOptIn"], true);
    }

    #[test]
    fn reject_invalid_default_currency() {
        let ctx = DbTestContext::new();
        let client = make_api_client();

        let body = r#"{"newsOptIn": true, "defaultCurrency": "chf"}"#;
        let status = post(&client, &ctx, "/profile", body);
        assert_eq!(status, Status::UnprocessableEntity);

        // Nothing was changed
        let profile = get_profile(&client, &ctx);
        assert_eq!(profile["newsOptIn"], false);
        assert_eq!(profile.get("defaultCurrency"), None);
    }

    /// Add a glider and return its ID.
    fn add_glider(ctx: &DbTestContext, user_id: i32, cost: Option<i32>, currency: Option<&str>) -> i32 {
        data::create_glider(
            &mut ctx.force_get_conn(),
            NewGlider {
                user_id,
                manufacturer: "Ozone".into(),
                model: "Enzo 2".into(),
                cost,
                cost_currency: currency.map(Into::into),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    /// Add a repair and return its ID.
    fn add_repair(ctx: &DbTestContext, glider_id: i32, cost: i32, currency: Option<&str>) -> i32 {
        data::create_glider_event(
            &mut ctx.force_get_conn(),
            &NewGliderEvent {
                glider_id,
                event_type: GliderEventType::Repair,
                event_date: civil::date(2025, 3, 1),
                performed_by: None,
                cost: Some(cost),
                cost_currency: currency.map(Into::into),
                notes: None,
                flight_id: None,
                counts_for_next_inspection: false,
                next_inspection_months: None,
                next_inspection_hours: None,
            },
        )
        .unwrap()
        .id
    }

    fn glider_currency(ctx: &DbTestContext, id: i32) -> Option<String> {
        data::get_glider_by_id(&mut ctx.force_get_conn(), id)
            .unwrap()
            .cost_currency
    }

    fn event_currency(ctx: &DbTestContext, id: i32) -> Option<String> {
        data::get_glider_event_by_id(&mut ctx.force_get_conn(), id)
            .unwrap()
            .cost_currency
    }

    #[test]
    fn set_missing_cost_currencies() {
        let ctx = DbTestContext::new();
        let client = make_api_client();
        let (user1, user2) = (ctx.testuser1.user.id, ctx.testuser2.user.id);
        let unknown = add_glider(&ctx, user1, Some(100), None);
        let euro = add_glider(&ctx, user1, Some(200), Some("EUR"));
        let free_of_cost = add_glider(&ctx, user1, None, None);
        let unknown_event = add_repair(&ctx, unknown, 0, None);
        let euro_event = add_repair(&ctx, unknown, 50, Some("EUR"));
        let other_user = add_glider(&ctx, user2, Some(300), None);
        let other_user_event = add_repair(&ctx, other_user, 30, None);
        assert_eq!(get_profile(&client, &ctx)["costsWithoutCurrency"], 2);

        let path = "/profile/set-missing-cost-currencies";
        let status = post(&client, &ctx, path, r#"{"currency": "CHF"}"#);
        assert_eq!(status, Status::NoContent);

        // Only the unknown currencies of this user are set
        assert_eq!(get_profile(&client, &ctx)["costsWithoutCurrency"], 0);
        assert_eq!(glider_currency(&ctx, unknown).as_deref(), Some("CHF"));
        assert_eq!(event_currency(&ctx, unknown_event).as_deref(), Some("CHF"));
        assert_eq!(glider_currency(&ctx, euro).as_deref(), Some("EUR"));
        assert_eq!(event_currency(&ctx, euro_event).as_deref(), Some("EUR"));
        assert_eq!(glider_currency(&ctx, free_of_cost), None);
        assert_eq!(glider_currency(&ctx, other_user), None);
        assert_eq!(event_currency(&ctx, other_user_event), None);
    }

    #[test]
    fn reject_invalid_missing_cost_currency() {
        let ctx = DbTestContext::new();
        let client = make_api_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id, Some(100), None);

        let path = "/profile/set-missing-cost-currencies";
        let status = post(&client, &ctx, path, r#"{"currency": "chf"}"#);
        assert_eq!(status, Status::UnprocessableEntity);
        assert_eq!(glider_currency(&ctx, glider_id), None);
    }

    #[test]
    fn set_missing_cost_currencies_requires_login() {
        let _ctx = DbTestContext::new();
        let client = make_api_client();
        let resp = client
            .post("/profile/set-missing-cost-currencies")
            .header(ContentType::JSON)
            .body(r#"{"currency": "CHF"}"#)
            .dispatch();
        assert_eq!(resp.status(), Status::Unauthorized);
    }
}
