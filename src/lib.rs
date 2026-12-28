//! Flugbuech API library. Used by the API server (`src/main.rs`) and by the
//! dev seed binary (`src/bin/seed.rs`).

#![allow(clippy::needless_borrow)]

#[macro_use]
extern crate diesel;
extern crate diesel_migrations;

pub mod auth;
pub mod cors;
pub mod csv;
pub mod currency;
pub mod data;
pub mod flights;
pub mod glider_event_documents;
pub mod glider_events;
pub mod glider_names;
pub mod gliders;
pub mod locations;
pub mod migrate;
pub mod models;
pub mod process_igc;
pub mod profile;
pub mod responders;
pub mod schema;
pub mod stats;
#[cfg(test)]
mod test_utils;
pub mod xcontest;

use jiff::{civil, tz::TimeZone, Timestamp};
use serde::Deserialize;

// Limits
//
// Note: Other limits are configured in Rocket.toml!
pub const MAX_IGC_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_CSV_UPLOAD_BYTES: u64 = 10 * 1024 * 1024;

pub const NAME: &str = "flugbuech-api";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DESCRIPTION: &str = "Paragliding flight book.";

// Date and time

/// Interpret a civil (naive) date-time as UTC.
///
/// Panics if the date-time is outside the range supported by [`Timestamp`]
/// (only possible for dates in the years -9999 or 9999).
pub fn utc_timestamp(datetime: civil::DateTime) -> Timestamp {
    TimeZone::UTC
        .to_timestamp(datetime)
        .expect("date-time out of range")
}

/// Return the UTC date of a timestamp.
pub fn utc_date(timestamp: Timestamp) -> civil::Date {
    TimeZone::UTC.to_datetime(timestamp).date()
}

// Text

/// Treat empty or whitespace-only text as no text.
pub fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty())
}

// Config

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Config {
    /// Allowed CORS origin.
    ///
    /// - Set to `*` to allow CORS requests from all origins
    /// - Set to a specific origin to allow CORS requests from that origin
    pub cors_allow_origin: Option<String>,
}
