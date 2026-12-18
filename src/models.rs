use std::{
    fmt::{self, Display},
    io::Write,
};

use diesel::{
    deserialize::{self, FromSql, FromSqlRow},
    expression::AsExpression,
    pg::{Pg, PgValue},
    serialize::{self, IsNull, Output, ToSql},
    sql_types::{BigInt, Bool, Date, Double, Integer, Nullable, Text},
    Associations, Identifiable, Queryable, Selectable,
};
use jiff::{civil, Timestamp};
use postgis_diesel::{sql_types::Geography, types::Point};
use serde::{Deserialize, Serialize};

use crate::schema::{flights, glider_events, gliders, igcs, locations, users};

#[derive(Identifiable, Queryable, Serialize, PartialEq, Debug, Clone)]
#[diesel(table_name = users)]
pub struct User {
    pub id: i32,
    pub username: String,
    /// Password is automatically hashed on insert or update
    /// by a PostgreSQL trigger.
    pub password: String,
    /// Last used glider
    pub last_glider_id: Option<i32>,
    /// E-mail address
    pub email: String,
    /// When the user was created
    pub signed_up: Timestamp,
    /// Whether the user has opted in to receive news
    pub news_opt_in: bool,
}

#[derive(Identifiable, Queryable, Associations, AsChangeset, Serialize, PartialEq, Debug, Clone)]
#[diesel(treat_none_as_null = true)]
#[diesel(belongs_to(User, foreign_key = user_id))]
#[diesel(table_name = gliders)]
pub struct Glider {
    pub id: i32,
    pub user_id: i32,
    /// The model name, e.g. "Epsilon 8"
    pub model: String,
    /// The manufacturer name, e.g. "Advance"
    pub manufacturer: String,
    /// When was the glider acquired?
    pub since: Option<civil::Date>,
    /// When was the glider sold / given away / thrown away?
    pub until: Option<civil::Date>,
    /// Where did you get the glider from? (e.g. a shop, or a website)
    pub source: Option<String>,
    /// How much did the glider cost, in your currency?
    pub cost: Option<i32>,
    /// Add arbitrary comments about this glider
    pub comment: Option<String>,
}

/// Type of a glider maintenance or incident event.
///
/// Stored in the `glider_event_type` text domain and serialized with the same
/// snake_case identifiers in the API.
#[derive(AsExpression, FromSqlRow, Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy)]
#[diesel(sql_type = Text)]
#[serde(rename_all = "snake_case")]
pub enum GliderEventType {
    OfficialInspection,
    ProfessionalInspection,
    SelfInspection,
    Repair,
    TreeLanding,
    Other,
}

impl GliderEventType {
    pub const ALL: [Self; 6] = [
        Self::OfficialInspection,
        Self::ProfessionalInspection,
        Self::SelfInspection,
        Self::Repair,
        Self::TreeLanding,
        Self::Other,
    ];

    /// The stable identifier, as stored in the database and used in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OfficialInspection => "official_inspection",
            Self::ProfessionalInspection => "professional_inspection",
            Self::SelfInspection => "self_inspection",
            Self::Repair => "repair",
            Self::TreeLanding => "tree_landing",
            Self::Other => "other",
        }
    }

    /// Whether an event of this type determines the next inspection.
    ///
    /// Official inspections always do, professional inspections only when
    /// explicitly marked. Keep in sync with [`Self::qualifies_sql`].
    pub fn qualifies_for_next_inspection(self, counts_for_next_inspection: bool) -> bool {
        match self {
            Self::OfficialInspection => true,
            Self::ProfessionalInspection => counts_for_next_inspection,
            Self::SelfInspection | Self::Repair | Self::TreeLanding | Self::Other => false,
        }
    }

    /// SQL condition equivalent to [`Self::qualifies_for_next_inspection`] for
    /// the `glider_events` table aliased as `alias`.
    pub fn qualifies_sql(alias: &str) -> String {
        format!(
            "({alias}.event_type = '{official}' \
             OR ({alias}.event_type = '{professional}' AND {alias}.counts_for_next_inspection))",
            official = Self::OfficialInspection.as_str(),
            professional = Self::ProfessionalInspection.as_str(),
        )
    }
}

impl ToSql<Text, Pg> for GliderEventType {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> serialize::Result {
        out.write_all(self.as_str().as_bytes())?;
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Pg> for GliderEventType {
    fn from_sql(bytes: PgValue<'_>) -> deserialize::Result<Self> {
        let value = std::str::from_utf8(bytes.as_bytes())?;
        match Self::ALL
            .iter()
            .copied()
            .find(|event_type| event_type.as_str() == value)
        {
            Some(event_type) => Ok(event_type),
            None => Err(format!("Unknown glider event type: {value}").into()),
        }
    }
}

#[derive(Identifiable, Queryable, Associations, AsChangeset, Serialize, PartialEq, Debug, Clone)]
#[diesel(treat_none_as_null = true)]
#[diesel(belongs_to(Glider, foreign_key = glider_id))]
#[diesel(table_name = glider_events)]
pub struct GliderEvent {
    pub id: i32,
    pub glider_id: i32,
    pub event_type: GliderEventType,
    pub event_date: civil::Date,
    pub performed_by: Option<String>,
    pub cost: Option<i32>,
    pub notes: Option<String>,
    pub flight_id: Option<i32>,
    /// Whether a professional inspection determines the next inspection.
    pub counts_for_next_inspection: bool,
    /// Calendar months until the next inspection.
    pub next_inspection_months: Option<i32>,
    /// Total accumulated flight hours at which the next inspection is due.
    pub next_inspection_hours: Option<i32>,
}

#[derive(Insertable)]
#[diesel(table_name = glider_events)]
pub struct NewGliderEvent {
    pub glider_id: i32,
    pub event_type: GliderEventType,
    pub event_date: civil::Date,
    pub performed_by: Option<String>,
    pub cost: Option<i32>,
    pub notes: Option<String>,
    pub flight_id: Option<i32>,
    pub counts_for_next_inspection: bool,
    pub next_inspection_months: Option<i32>,
    pub next_inspection_hours: Option<i32>,
}

impl Display for Glider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        write!(f, "{} {}", self.manufacturer, self.model)
    }
}

#[derive(Debug, QueryableByName, Serialize)]
#[diesel(table_name = gliders)]
pub struct GliderWithStats {
    // For field descriptions, see `Glider` model
    #[diesel(sql_type = Integer)]
    pub id: i32,
    #[diesel(sql_type = Integer)]
    pub user_id: i32,
    #[diesel(sql_type = Text)]
    pub model: String,
    #[diesel(sql_type = Text)]
    pub manufacturer: String,
    #[diesel(sql_type = Nullable<Date>)]
    pub since: Option<civil::Date>,
    #[diesel(sql_type = Nullable<Date>)]
    pub until: Option<civil::Date>,
    #[diesel(sql_type = Nullable<Text>)]
    pub source: Option<String>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub cost: Option<i32>,
    #[diesel(sql_type = Nullable<Text>)]
    pub comment: Option<String>,
    #[diesel(sql_type = BigInt)]
    pub flights: i64,
    #[diesel(sql_type = BigInt)]
    pub seconds: i64,
    #[diesel(sql_type = Bool)]
    pub seconds_complete: bool,
    #[diesel(sql_type = Nullable<Date>)]
    pub next_inspection_due_date: Option<civil::Date>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub next_inspection_hours: Option<i32>,
}

#[derive(Insertable, Default)]
#[diesel(table_name = gliders)]
pub struct NewGlider {
    pub user_id: i32,
    pub model: String,
    pub manufacturer: String,
    pub since: Option<civil::Date>,
    pub until: Option<civil::Date>,
    pub source: Option<String>,
    pub cost: Option<i32>,
    pub comment: Option<String>,
}

#[derive(Identifiable, Queryable, Associations, AsChangeset, Serialize, PartialEq, Debug, Clone)]
#[diesel(treat_none_as_null = true)]
#[diesel(belongs_to(User, foreign_key = user_id))]
#[diesel(table_name = locations)]
pub struct Location {
    pub id: i32,
    pub name: String,
    pub country: String,
    pub elevation: i32,
    pub user_id: i32,
    pub geog: Option<Point>,
}

#[derive(Insertable, Default)]
#[diesel(table_name = locations)]
pub struct NewLocation {
    pub name: String,
    pub country: String,
    pub elevation: i32,
    pub user_id: i32,
    pub geog: Option<Point>,
}

#[derive(QueryableByName, PartialEq, Debug, Clone)]
pub struct LocationWithDistance {
    #[diesel(sql_type = Integer)]
    pub id: i32,
    #[diesel(sql_type = Text)]
    pub name: String,
    #[diesel(sql_type = Text)]
    pub country: String,
    #[diesel(sql_type = Integer)]
    pub elevation: i32,
    #[diesel(sql_type = Integer)]
    pub user_id: i32,
    #[diesel(sql_type = Geography)]
    pub geog: Point,
    #[diesel(sql_type = Double)]
    pub distance: f64,
}

/// Locations with a count (e.g. landing count).
#[derive(QueryableByName, Serialize, PartialEq, Debug, Clone)]
pub struct LocationWithCount {
    #[diesel(sql_type = Integer)]
    pub id: i32,
    #[diesel(sql_type = Text)]
    pub name: String,
    #[diesel(sql_type = Text)]
    pub country: String,
    #[diesel(sql_type = Integer)]
    pub elevation: i32,
    #[diesel(sql_type = Integer)]
    pub user_id: i32,
    #[diesel(sql_type = Nullable<Geography>)]
    pub geog: Option<Point>,
    #[diesel(sql_type = BigInt)]
    pub count: i64,
}

#[derive(
    Identifiable, Queryable, Selectable, Associations, AsChangeset, Serialize, PartialEq, Debug, Clone,
)]
#[diesel(treat_none_as_null = true)]
#[diesel(belongs_to(User, foreign_key = user_id))]
#[diesel(belongs_to(Glider, foreign_key = glider_id))]
#[diesel(table_name = flights)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Flight {
    /// Primary key
    pub id: i32,
    /// The user-defined flight number
    pub number: Option<i32>,
    /// The pilot
    pub user_id: i32,
    /// The glider
    pub glider_id: Option<i32>,
    /// Launch location
    pub launch_at: Option<i32>,
    /// Landing location
    pub landing_at: Option<i32>,
    /// Date of launch (UTC). Always set if a launch or landing time is set.
    pub launch_date: Option<civil::Date>,
    /// Time of launch
    pub launch_time: Option<Timestamp>,
    /// Time of landing
    pub landing_time: Option<Timestamp>,
    /// GPS track length
    pub track_distance: Option<f32>,
    /// XContest tracktype (free_flight, flat_triangle or fai_triangle)
    /// TODO: Proper newtype
    pub xcontest_tracktype: Option<String>,
    /// XContest distance
    pub xcontest_distance: Option<f32>,
    /// XContest URL
    pub xcontest_url: Option<String>,
    /// Comment your flight
    pub comment: Option<String>,
    /// Link to a video of your flight
    pub video_url: Option<String>,
    /// When the flight was entered into Flugbuech
    pub created_at: Timestamp,
    /// Whether you hiked up to launch
    pub hikeandfly: bool,
}

#[derive(Insertable, Default)]
#[diesel(table_name = flights)]
pub struct NewFlight {
    /// The user-defined flight number
    pub number: Option<i32>,
    /// The pilot
    pub user_id: i32,
    /// The glider
    pub glider_id: Option<i32>,
    /// Launch location
    pub launch_at: Option<i32>,
    /// Landing location
    pub landing_at: Option<i32>,
    /// Date of launch (UTC). Always set if a launch or landing time is set.
    pub launch_date: Option<civil::Date>,
    /// Time of launch
    pub launch_time: Option<Timestamp>,
    /// Time of landing
    pub landing_time: Option<Timestamp>,
    /// GPS track length
    pub track_distance: Option<f32>,
    /// XContest tracktype (free_flight, flat_triangle or fai_triangle)
    pub xcontest_tracktype: Option<String>,
    /// XContest distance
    pub xcontest_distance: Option<f32>,
    /// XContest URL
    pub xcontest_url: Option<String>,
    /// Comment your flight
    pub comment: Option<String>,
    /// Link to a video of your flight
    pub video_url: Option<String>,
    /// Whether you hiked up to launch
    pub hikeandfly: bool,
}

#[derive(Identifiable, Queryable, Insertable, PartialEq, Debug, Clone)]
#[diesel(primary_key(flight_id))]
#[diesel(table_name = igcs)]
pub struct Igc {
    /// The flight
    pub flight_id: i32,
    /// IGC file contents
    pub data: Vec<u8>,
}
