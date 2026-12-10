//! Flugbuech API library. Used by the API server (`src/main.rs`) and by the
//! dev seed binary (`src/bin/seed.rs`).

#![allow(clippy::needless_borrow)]

#[macro_use]
extern crate diesel;
extern crate diesel_migrations;

pub mod auth;
pub mod cors;
pub mod csv;
pub mod data;
pub mod flights;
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

use serde::Deserialize;

// Limits
//
// Note: Other limits are configured in Rocket.toml!
pub const MAX_IGC_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_CSV_UPLOAD_BYTES: u64 = 10 * 1024 * 1024;

pub const NAME: &str = "flugbuech-api";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DESCRIPTION: &str = "Paragliding flight book.";

// Config

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Config {
    /// Allowed CORS origin.
    ///
    /// - Set to `*` to allow CORS requests from all origins
    /// - Set to a specific origin to allow CORS requests from that origin
    pub cors_allow_origin: Option<String>,
}
