//! CSV import and export of flights.
//!
//! Both directions use the same CSV format, defined by [`CsvRecord`], so an
//! exported file can be re-imported.

use diesel::PgConnection;
use rocket::{routes, Route};
use serde::{Deserialize, Serialize};

use crate::{
    data,
    glider_names::{glider_names, GliderNameParts},
    models::User,
};

mod export;
mod import;

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![
        import::process_csv,
        export::export_csv,
        export::export_csv_nologin
    ]
}

// Helpers

/// Maps database IDs of gliders or locations to their names as they appear in
/// the CSV file, and back.
///
/// Used by both import (name → ID) and export (ID → name), so that exported
/// files can be re-imported. If several entries share a name, the first one
/// wins.
struct NameTable(Vec<NameEntry>);

struct NameEntry {
    id: i32,
    name: String,
    /// Other names accepted on import if they match only this entry, e.g.
    /// glider names from older exports
    aliases: Vec<String>,
}

impl NameTable {
    /// All gliders of the user, named as described in
    /// [`glider_names`](crate::glider_names).
    ///
    /// Older exports named gliders "<manufacturer> <model>" or, when the name
    /// is shared with other gliders, without the suffix. These names are
    /// accepted on import as long as they match only one glider.
    fn for_gliders(conn: &mut PgConnection, user: &User) -> Self {
        let gliders = data::get_gliders_for_user(conn, user);
        let names = glider_names(gliders.iter().map(Into::into));
        Self(
            gliders
                .iter()
                .map(|glider| {
                    let parts = GliderNameParts::from(glider);
                    NameEntry {
                        id: glider.id,
                        name: names[&glider.id].clone(),
                        aliases: vec![
                            parts.base_name(),
                            format!("{} {}", glider.manufacturer, glider.model),
                        ],
                    }
                })
                .collect(),
        )
    }

    /// All locations of the user, named by their location name.
    fn for_locations(conn: &mut PgConnection, user: &User) -> Self {
        Self(
            data::get_locations_for_user(conn, user)
                .into_iter()
                .map(|location| NameEntry {
                    id: location.id,
                    name: location.name,
                    aliases: vec![],
                })
                .collect(),
        )
    }

    fn id_for_name(&self, name: &str) -> Option<i32> {
        if let Some(entry) = self.0.iter().find(|entry| entry.name == name) {
            return Some(entry.id);
        }
        let mut alias_matches = self
            .0
            .iter()
            .filter(|entry| entry.aliases.iter().any(|alias| alias == name));
        match (alias_matches.next(), alias_matches.next()) {
            (Some(entry), None) => Some(entry.id),
            _ => None,
        }
    }

    fn name_for_id(&self, id: i32) -> Option<&str> {
        self.0
            .iter()
            .find_map(|entry| (entry.id == id).then_some(entry.name.as_str()))
    }
}

// Helper types

static VALID_HEADERS: [&str; 14] = [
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
