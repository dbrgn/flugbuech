//! CSV import and export of flights.
//!
//! Both directions use the same CSV format, defined by [`CsvRecord`], so an
//! exported file can be re-imported.

use rocket::{routes, Route};
use serde::{Deserialize, Serialize};

mod export;
mod import;

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![import::process_csv, export::export_csv]
}

// Helper types

static VALID_HEADERS: [&'static str; 14] = [
    "number",
    "date",
    "glider",
    "launch_site",
    "launch_time_utc",
    "landing_site",
    "landing_time_utc",
    "track_distance",
    "hikeandfly",
    "comment",
    "xcontest_url",
    "xcontest_tracktype",
    "xcontest_scored_distance",
    "video_url",
];

#[derive(Debug, Deserialize, Serialize)]
struct CsvRecord {
    number: Option<i32>,
    date: Option<String>,
    glider: Option<String>,
    launch_site: Option<String>,
    launch_time_utc: Option<String>,
    landing_site: Option<String>,
    landing_time_utc: Option<String>,
    track_distance: Option<f32>,
    hikeandfly: Option<bool>,
    comment: Option<String>,
    xcontest_url: Option<String>,
    xcontest_tracktype: Option<String>,
    xcontest_scored_distance: Option<f32>,
    video_url: Option<String>,
}
