use std::io::Write;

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

use crate::schema::{flights, glider_event_documents, glider_events, gliders, igcs, locations, users};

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
    /// Currency to preselect when entering costs (ISO 4217 code)
    pub default_currency: Option<String>,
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
    /// How much did the glider cost? See `cost_currency` for the currency.
    pub cost: Option<i32>,
    /// Currency of the cost (ISO 4217 code). If there is a cost without a
    /// currency, its currency is unknown.
    pub cost_currency: Option<String>,
    /// Add arbitrary comments about this glider
    pub comment: Option<String>,
    /// The serial number, as printed on the glider's label
    pub serial_number: Option<String>,
    /// The size, in the manufacturer's notation, e.g. "ML" or "23"
    pub size: Option<String>,
    /// The color or color scheme, e.g. "Red / white"
    pub color: Option<String>,
    /// The certification class, e.g. EN B
    pub certification: Option<GliderCertification>,
    /// The certified takeoff weight range, e.g. "75-95 kg"
    pub weight_range: Option<String>,
    /// The year in which the glider was manufactured
    pub year_of_manufacture: Option<i32>,
    /// Number of flights with the glider before it was logged here, e.g. by
    /// a previous owner
    pub prior_flights: Option<i32>,
    /// Whole flight hours with the glider before it was logged here, e.g. by
    /// a previous owner
    pub prior_hours: Option<i32>,
}

/// Implement [`ToSql`] and [`FromSql`] for a `Text` enum with an `ALL` list
/// of variants and an `as_str` method returning the stored identifier.
macro_rules! text_enum_sql {
    ($type:ty, $description:literal) => {
        impl ToSql<Text, Pg> for $type {
            fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> serialize::Result {
                out.write_all(self.as_str().as_bytes())?;
                Ok(IsNull::No)
            }
        }

        impl FromSql<Text, Pg> for $type {
            fn from_sql(bytes: PgValue<'_>) -> deserialize::Result<Self> {
                let value = std::str::from_utf8(bytes.as_bytes())?;
                match Self::ALL
                    .iter()
                    .copied()
                    .find(|variant| variant.as_str() == value)
                {
                    Some(variant) => Ok(variant),
                    None => Err(format!(concat!("Unknown ", $description, ": {}"), value).into()),
                }
            }
        }
    };
}

/// Certification class of a glider.
///
/// Stored in the `glider_certification` text domain and serialized with the
/// same snake_case identifiers in the API.
#[derive(AsExpression, FromSqlRow, Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy)]
#[diesel(sql_type = Text)]
#[serde(rename_all = "snake_case")]
pub enum GliderCertification {
    /// EN A
    EnA,
    /// EN B
    EnB,
    /// EN C
    EnC,
    /// EN D
    EnD,
    /// CCC, for competition gliders
    Ccc,
    /// LTF 1, the German classes of older gliders
    #[serde(rename = "ltf_1")]
    Ltf1,
    /// LTF 1-2
    #[serde(rename = "ltf_1_2")]
    Ltf1_2,
    /// LTF 2
    #[serde(rename = "ltf_2")]
    Ltf2,
    /// LTF 2-3
    #[serde(rename = "ltf_2_3")]
    Ltf2_3,
    /// LTF 3
    #[serde(rename = "ltf_3")]
    Ltf3,
    /// Not certified at all
    Uncertified,
    /// Any other certification
    Other,
}

impl GliderCertification {
    pub const ALL: [Self; 12] = [
        Self::EnA,
        Self::EnB,
        Self::EnC,
        Self::EnD,
        Self::Ccc,
        Self::Ltf1,
        Self::Ltf1_2,
        Self::Ltf2,
        Self::Ltf2_3,
        Self::Ltf3,
        Self::Uncertified,
        Self::Other,
    ];

    /// The stable identifier, as stored in the database and used in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnA => "en_a",
            Self::EnB => "en_b",
            Self::EnC => "en_c",
            Self::EnD => "en_d",
            Self::Ccc => "ccc",
            Self::Ltf1 => "ltf_1",
            Self::Ltf1_2 => "ltf_1_2",
            Self::Ltf2 => "ltf_2",
            Self::Ltf2_3 => "ltf_2_3",
            Self::Ltf3 => "ltf_3",
            Self::Uncertified => "uncertified",
            Self::Other => "other",
        }
    }
}

text_enum_sql!(GliderCertification, "glider certification");

/// Type of a glider maintenance or incident event.
///
/// Stored in the `glider_event_type` text domain and serialized with the same
/// snake_case identifiers in the API.
#[derive(AsExpression, FromSqlRow, Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy)]
#[diesel(sql_type = Text)]
#[serde(rename_all = "snake_case")]
pub enum GliderEventType {
    /// A legally or manufacturer-required inspection. Always determines the
    /// next inspection.
    OfficialInspection,
    /// An inspection by a flight school, workshop or independent check company
    /// without official status. Only determines the next inspection if the
    /// pilot marks it as counting toward it, e.g. after the warranty.
    ProfessionalInspection,
    /// An inspection by the pilot. Never determines the next inspection, and
    /// has no performer or cost.
    SelfInspection,
    /// A repair of the glider, e.g. replaced lines after an incident.
    Repair,
    /// A landing in a tree. An incident, which can be linked to the flight
    /// during which it happened, and has no performer or cost.
    TreeLanding,
    /// An incident other than a tree landing, e.g. a hard landing or a
    /// collapse. Can be linked to a flight, and has no performer or cost.
    OtherIncident,
    /// Any other event that is not an incident, e.g. the registration number
    /// was added to the wing.
    Other,
}

impl GliderEventType {
    pub const ALL: [Self; 7] = [
        Self::OfficialInspection,
        Self::ProfessionalInspection,
        Self::SelfInspection,
        Self::Repair,
        Self::TreeLanding,
        Self::OtherIncident,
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
            Self::OtherIncident => "other_incident",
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
            Self::SelfInspection | Self::Repair | Self::TreeLanding | Self::OtherIncident | Self::Other => {
                false
            }
        }
    }

    /// Whether an event of this type can have a performer and a cost.
    ///
    /// Inspections by others, repairs and other events can be performed by
    /// someone. Self-inspections and incidents aren't, and the costs of fixing
    /// an incident's damage belong to a separate repair. Keep in sync with the
    /// database constraint.
    pub fn has_performer_and_cost(self) -> bool {
        match self {
            Self::OfficialInspection | Self::ProfessionalInspection | Self::Repair | Self::Other => true,
            Self::SelfInspection | Self::TreeLanding | Self::OtherIncident => false,
        }
    }

    /// Whether an event of this type can be linked to the flight during which
    /// it happened. Only incidents happen during a flight. Keep in sync with
    /// the database constraint.
    pub fn can_link_flight(self) -> bool {
        match self {
            Self::TreeLanding | Self::OtherIncident => true,
            Self::OfficialInspection
            | Self::ProfessionalInspection
            | Self::SelfInspection
            | Self::Repair
            | Self::Other => false,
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

text_enum_sql!(GliderEventType, "glider event type");

/// An entry in the maintenance and incident history of a glider.
#[derive(Identifiable, Queryable, Associations, Serialize, PartialEq, Debug, Clone)]
#[diesel(belongs_to(Glider, foreign_key = glider_id))]
#[diesel(table_name = glider_events)]
pub struct GliderEvent {
    /// Database ID of the event
    pub id: i32,
    /// The glider this event belongs to
    pub glider_id: i32,
    /// What kind of event this is, which also determines the allowed fields
    pub event_type: GliderEventType,
    /// When the event happened
    pub event_date: civil::Date,
    /// Who performed the work, e.g. a workshop or an inspection body (free
    /// text, not a Flugbuech user). Only for types with a performer, see
    /// [`GliderEventType::has_performer_and_cost`].
    pub performed_by: Option<String>,
    /// What the event cost, see `cost_currency` for the currency. Only for
    /// types with a cost, see [`GliderEventType::has_performer_and_cost`].
    pub cost: Option<i32>,
    /// Currency of the cost (ISO 4217 code). If there is a cost without a
    /// currency, its currency is unknown.
    pub cost_currency: Option<String>,
    /// Free text notes
    pub notes: Option<String>,
    /// The flight during which the event happened. Only for incidents, see
    /// [`GliderEventType::can_link_flight`]. Cleared when the flight is deleted.
    pub flight_id: Option<i32>,
    /// Whether a professional inspection counts toward the next inspection,
    /// i.e. determines it like an official one. Always false for other types.
    pub counts_for_next_inspection: bool,
    /// Calendar months from the event date until the next inspection (1 to
    /// 120). Only for qualifying inspections, see
    /// [`GliderEventType::qualifies_for_next_inspection`].
    pub next_inspection_months: Option<i32>,
    /// Flight hours after this inspection until the next inspection. Only for
    /// qualifying inspections, see
    /// [`GliderEventType::qualifies_for_next_inspection`].
    pub next_inspection_hours: Option<i32>,
}

/// A glider event to create, or the new values of an event to update.
#[derive(Insertable, AsChangeset)]
#[diesel(treat_none_as_null = true)]
#[diesel(table_name = glider_events)]
pub struct NewGliderEvent {
    pub glider_id: i32,
    pub event_type: GliderEventType,
    pub event_date: civil::Date,
    pub performed_by: Option<String>,
    pub cost: Option<i32>,
    pub cost_currency: Option<String>,
    pub notes: Option<String>,
    pub flight_id: Option<i32>,
    pub counts_for_next_inspection: bool,
    pub next_inspection_months: Option<i32>,
    pub next_inspection_hours: Option<i32>,
}

/// Maximum size of a glider event document.
pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

/// Maximum number of documents attached to one glider event.
pub const MAX_DOCUMENTS_PER_EVENT: i64 = 5;

/// The file type of a glider event document.
#[derive(AsExpression, FromSqlRow, Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy)]
#[diesel(sql_type = Text)]
pub enum DocumentContentType {
    #[serde(rename = "application/pdf")]
    Pdf,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
}

impl DocumentContentType {
    pub const ALL: [Self; 3] = [Self::Pdf, Self::Png, Self::Jpeg];

    /// The media type, as stored in the database and used in the API.
    pub fn as_media_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }

    /// The conventional file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    /// Whether a file extension (without the dot, in any case) is common for
    /// this type.
    pub fn accepts_extension(self, extension: &str) -> bool {
        let extension = extension.to_ascii_lowercase();
        match self {
            Self::Pdf => extension == "pdf",
            Self::Png => extension == "png",
            Self::Jpeg => extension == "jpg" || extension == "jpeg",
        }
    }
}

impl ToSql<Text, Pg> for DocumentContentType {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> serialize::Result {
        out.write_all(self.as_media_type().as_bytes())?;
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Pg> for DocumentContentType {
    fn from_sql(bytes: PgValue<'_>) -> deserialize::Result<Self> {
        let value = std::str::from_utf8(bytes.as_bytes())?;
        match Self::ALL.iter().copied().find(|t| t.as_media_type() == value) {
            Some(content_type) => Ok(content_type),
            None => Err(format!("Unknown document content type: {value}").into()),
        }
    }
}

/// The metadata of a document attached to a glider event, without its data.
#[derive(Queryable, Selectable, Serialize, PartialEq, Debug, Clone)]
#[diesel(table_name = glider_event_documents)]
pub struct GliderEventDocumentInfo {
    /// Database ID of the document
    pub id: i32,
    /// The event this document is attached to
    pub glider_event_id: i32,
    /// The original file name, sanitized
    pub filename: String,
    /// The file type, determined from the file contents
    pub content_type: DocumentContentType,
    /// Size of the file in bytes
    pub size_bytes: i32,
    /// When the document was uploaded
    pub uploaded_at: Timestamp,
}

/// A document attached to a glider event, including its data. Only meant for
/// downloads, listings use [`GliderEventDocumentInfo`].
#[derive(Queryable, Selectable, PartialEq, Debug, Clone)]
#[diesel(table_name = glider_event_documents)]
pub struct GliderEventDocument {
    /// Database ID of the document
    pub id: i32,
    /// The event this document is attached to
    pub glider_event_id: i32,
    /// The original file name, sanitized
    pub filename: String,
    /// The file type, determined from the file contents
    pub content_type: DocumentContentType,
    /// Size of the file in bytes
    pub size_bytes: i32,
    /// When the document was uploaded
    pub uploaded_at: Timestamp,
    /// The file contents
    pub data: Vec<u8>,
}

/// A document to attach to a glider event.
#[derive(Insertable)]
#[diesel(table_name = glider_event_documents)]
pub struct NewGliderEventDocument {
    pub glider_event_id: i32,
    pub filename: String,
    pub content_type: DocumentContentType,
    pub size_bytes: i32,
    pub data: Vec<u8>,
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
    pub cost_currency: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    pub comment: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    pub serial_number: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    pub size: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    pub color: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    pub certification: Option<GliderCertification>,
    #[diesel(sql_type = Nullable<Text>)]
    pub weight_range: Option<String>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub year_of_manufacture: Option<i32>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub prior_flights: Option<i32>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub prior_hours: Option<i32>,
    #[diesel(sql_type = BigInt)]
    pub flights: i64,
    #[diesel(sql_type = BigInt)]
    pub seconds: i64,
    #[diesel(sql_type = Bool)]
    pub seconds_complete: bool,
    #[diesel(sql_type = Nullable<Date>)]
    pub next_inspection_due_date: Option<civil::Date>,
    #[diesel(sql_type = Nullable<Integer>)]
    pub next_inspection_due_after_flight_hours: Option<i32>,
    /// Type of the inspection that set the next inspection thresholds
    #[diesel(sql_type = Nullable<Text>)]
    pub next_inspection_event_type: Option<GliderEventType>,
    /// Date of the inspection that set the next inspection thresholds
    #[diesel(sql_type = Nullable<Date>)]
    pub next_inspection_event_date: Option<civil::Date>,
    /// Known flight time after that inspection
    #[diesel(sql_type = BigInt)]
    pub next_inspection_flight_seconds_since: i64,
    /// Whether all flights after that inspection have launch and landing times
    #[diesel(sql_type = Bool)]
    pub next_inspection_flight_seconds_since_complete: bool,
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
    pub cost_currency: Option<String>,
    pub comment: Option<String>,
    pub serial_number: Option<String>,
    pub size: Option<String>,
    pub color: Option<String>,
    pub certification: Option<GliderCertification>,
    pub weight_range: Option<String>,
    pub year_of_manufacture: Option<i32>,
    pub prior_flights: Option<i32>,
    pub prior_hours: Option<i32>,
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
