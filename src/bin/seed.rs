//! Dev seed: Create a `demo` user with a realistic flight book.
//!
//! Usage: `cargo run --bin seed`
//!
//! The demo user (and with it all its gliders, glider events, locations and
//! flights) is
//! deleted and recreated on every run. The generated data is deterministic.
//! Refuses to run against a non-local database unless `--force` is passed.

use std::{collections::HashMap, convert::TryFrom, env};

use anyhow::{bail, Context, Result};
use diesel::{prelude::*, PgConnection};
use flugbuech_api::{
    data,
    glider_event_documents::detect_document_type,
    migrate,
    models::{
        GliderCertification, GliderEventType, NewFlight, NewGlider, NewGliderEvent, NewGliderEventDocument,
        NewLocation,
    },
    schema::users,
    utc_date, utc_timestamp,
};
use jiff::{civil, SignedDuration, Timestamp};
use postgis_diesel::types::Point;
use rand::{rngs::ChaCha8Rng, seq::IndexedRandom, RngExt, SeedableRng};

const USERNAME: &str = "demo";
const PASSWORD: &str = "demo";
/// Default currency of the demo user, also used for the glider events
const DEFAULT_CURRENCY: &str = "CHF";
const EMAIL: &str = "demo@example.com";
const FLIGHT_COUNT: usize = 350;
const RNG_SEED: u64 = 0x666c_7567_6275_6368; // "flugbuch"

// Locations: (key, name, country, elevation, (lat, lon))
type SiteDef = (&'static str, &'static str, &'static str, i32, Option<(f64, f64)>);
#[rustfmt::skip]
const SITES: &[SiteDef] = &[
    // Launches
    ("fiesch", "Fiesch, Kühboden", "CH", 2210, Some((46.4103, 8.1189))),
    ("first", "Grindelwald, First", "CH", 2167, Some((46.6596, 8.0542))),
    ("niesen", "Niesen, Startplatz Süd", "CH", 2265, Some((46.6444, 7.6489))),
    ("amden", "Amden, Walau", "CH", 1400, Some((47.1567, 9.1586))),
    ("ebenalp", "Ebenalp", "CH", 1594, Some((47.2849, 9.4116))),
    ("brunni", "Engelberg, Brunni", "CH", 1600, Some((46.8325, 8.4210))),
    ("rigi", "Rigi Kulm", "CH", 1768, Some((47.0563, 8.4856))),
    ("stoos", "Stoos, Fronalpstock", "CH", 1907, Some((46.9689, 8.6375))),
    ("weissenstein", "Weissenstein", "CH", 1280, Some((47.2508, 7.5100))),
    ("crap", "Crap Sogn Gion", "CH", 2220, Some((46.8466, 9.2297))),
    ("fanas", "Fanas, Eggli", "CH", 1810, Some((46.9939, 9.6825))),
    ("klewenalp", "Klewenalp", "CH", 1600, Some((46.9433, 8.4708))),
    ("verbier", "Verbier, Savoleyres", "CH", 2350, Some((46.1150, 7.2433))),
    ("bassano", "Bassano, Monte Grappa", "IT", 1550, Some((45.8131, 11.7397))),
    ("emberger", "Emberger Alm", "AT", 1760, Some((46.7700, 13.1300))),
    ("forclaz", "Col de la Forclaz", "FR", 1250, Some((45.8125, 6.2470))),
    // Hike & fly launches (the Säntis summit itself is closed: Jagdbanngebiet)
    ("chalbersaentis", "Chalbersäntis", "CH", 2376, Some((47.2480, 9.3520))),
    ("clariden", "Clariden", "CH", 3267, Some((46.8600, 8.8960))),
    ("pilatus", "Pilatus Kulm", "CH", 2070, Some((46.9790, 8.2550))),
    // Landings
    ("fiesch_lp", "Fiesch, Landeplatz", "CH", 1050, Some((46.4005, 8.1365))),
    ("grindelwald_lp", "Grindelwald, Landeplatz", "CH", 1030, Some((46.6240, 8.0400))),
    ("muelenen", "Mülenen", "CH", 697, Some((46.6532, 7.6842))),
    ("weesen", "Weesen", "CH", 430, Some((47.1350, 9.0960))),
    ("wasserauen", "Wasserauen", "CH", 871, Some((47.2837, 9.4271))),
    ("engelberg_lp", "Engelberg, Landeplatz", "CH", 1000, Some((46.8180, 8.4050))),
    ("greppen", "Greppen", "CH", 460, Some((47.0674, 8.4354))),
    ("weggis", "Weggis", "CH", 490, Some((47.0334, 8.4420))),
    ("brunnen", "Brunnen, Urmiberg", "CH", 436, Some((46.9987, 8.5954))),
    ("oberdorf", "Oberdorf SO", "CH", 650, Some((47.2290, 7.5050))),
    ("larnags", "Larnags", "CH", 1300, Some((46.8300, 9.2500))),
    ("gruesch", "Grüsch, Feld", "CH", 630, Some((46.9770, 9.6400))),
    ("beckenried", "Beckenried", "CH", 435, Some((46.9670, 8.4750))),
    ("chable", "Le Châble", "CH", 820, Some((46.0800, 7.2100))),
    ("semonzo", "Semonzo", "IT", 220, Some((45.8040, 11.7780))),
    ("greifenburg", "Greifenburg", "AT", 600, Some((46.7510, 13.1790))),
    ("doussard", "Doussard", "FR", 450, Some((45.7820, 6.2240))),
    ("planura", "Planurahütte", "CH", 2947, Some((46.8630, 8.8640))),
    ("linthal", "Linthal", "CH", 650, Some((46.9200, 9.0000))),
    ("unterwasser", "Unterwasser", "CH", 910, Some((47.1975, 9.3080))),
    ("kriens", "Kriens", "CH", 480, Some((47.0310, 8.2770))),
    // Without coordinates
    ("bauernhof", "Wiese beim Bauernhof", "CH", 800, None),
    ("schulhang", "Schulungshang", "CH", 900, None),
    // Never used in a flight
    ("generoso", "Monte Generoso", "CH", 1600, Some((45.9310, 9.0190))),
];

/// A launch site with its typical landings.
struct Launch {
    site: &'static str,
    /// Relative popularity
    weight: u32,
    /// Probability of a cross-country flight (0..1)
    xc: f64,
    hikeandfly: bool,
    landings: &'static [(&'static str, u32)],
}

#[rustfmt::skip]
const LAUNCHES: &[Launch] = &[
    Launch { site: "fiesch", weight: 3, xc: 0.45, hikeandfly: false, landings: &[("fiesch_lp", 1)] },
    Launch { site: "first", weight: 3, xc: 0.2, hikeandfly: false, landings: &[("grindelwald_lp", 1)] },
    Launch { site: "niesen", weight: 2, xc: 0.15, hikeandfly: false, landings: &[("muelenen", 1)] },
    Launch { site: "amden", weight: 4, xc: 0.15, hikeandfly: false, landings: &[("weesen", 5), ("bauernhof", 1)] },
    Launch { site: "ebenalp", weight: 4, xc: 0.15, hikeandfly: false, landings: &[("wasserauen", 1)] },
    Launch { site: "brunni", weight: 3, xc: 0.1, hikeandfly: false, landings: &[("engelberg_lp", 1)] },
    Launch { site: "rigi", weight: 3, xc: 0.1, hikeandfly: false, landings: &[("greppen", 2), ("weggis", 1)] },
    Launch { site: "stoos", weight: 2, xc: 0.1, hikeandfly: false, landings: &[("brunnen", 1)] },
    Launch { site: "weissenstein", weight: 2, xc: 0.2, hikeandfly: false, landings: &[("oberdorf", 1)] },
    Launch { site: "crap", weight: 1, xc: 0.2, hikeandfly: false, landings: &[("larnags", 1)] },
    Launch { site: "fanas", weight: 2, xc: 0.3, hikeandfly: false, landings: &[("gruesch", 1)] },
    Launch { site: "klewenalp", weight: 3, xc: 0.1, hikeandfly: false, landings: &[("beckenried", 1)] },
    Launch { site: "verbier", weight: 1, xc: 0.3, hikeandfly: false, landings: &[("chable", 1)] },
    Launch { site: "bassano", weight: 1, xc: 0.4, hikeandfly: false, landings: &[("semonzo", 1)] },
    Launch { site: "emberger", weight: 1, xc: 0.5, hikeandfly: false, landings: &[("greifenburg", 1)] },
    Launch { site: "forclaz", weight: 1, xc: 0.3, hikeandfly: false, landings: &[("doussard", 1)] },
    Launch { site: "schulhang", weight: 1, xc: 0.0, hikeandfly: false, landings: &[("schulhang", 1)] },
    Launch { site: "chalbersaentis", weight: 1, xc: 0.0, hikeandfly: true, landings: &[("unterwasser", 1)] },
    Launch { site: "clariden", weight: 1, xc: 0.0, hikeandfly: true, landings: &[("planura", 1), ("linthal", 2)] },
    Launch { site: "pilatus", weight: 1, xc: 0.0, hikeandfly: true, landings: &[("kriens", 1)] },
    Launch { site: "niesen", weight: 1, xc: 0.0, hikeandfly: true, landings: &[("muelenen", 1)] },
];

/// A glider of the demo user.
struct GliderDef {
    manufacturer: &'static str,
    model: &'static str,
    since: (i16, i8, i8),
    until: Option<(i16, i8, i8)>,
    cost: i32,
    cost_currency: &'static str,
    source: &'static str,
    /// Used for hike & fly flights
    hikeandfly: bool,
    serial_number: &'static str,
    size: &'static str,
    color: &'static str,
    certification: GliderCertification,
    /// Certified takeoff weight range
    weight_range: &'static str,
    year_of_manufacture: i32,
    /// Flights and hours by a previous owner
    prior: Option<(i32, i32)>,
}

#[rustfmt::skip]
const GLIDERS: &[GliderDef] = &[
    GliderDef {
        manufacturer: "Advance", model: "Alpha 7", since: (2015, 4, 1), until: Some((2017, 5, 31)),
        cost: 3200, cost_currency: "CHF", source: "Flugschule, gebraucht", hikeandfly: false,
        serial_number: "A7-26-1304-118", size: "26", color: "Blau / Weiss",
        certification: GliderCertification::EnA, weight_range: "75-95 kg", year_of_manufacture: 2013,
        prior: Some((140, 45)),
    },
    GliderDef {
        manufacturer: "Ozone", model: "Rush 5", since: (2017, 6, 1), until: Some((2020, 4, 30)),
        cost: 4100, cost_currency: "CHF", source: "Händler", hikeandfly: false,
        serial_number: "OZ-RU5-MS-17-2231", size: "MS", color: "Rot",
        certification: GliderCertification::EnB, weight_range: "75-95 kg", year_of_manufacture: 2017,
        prior: None,
    },
    GliderDef {
        manufacturer: "Advance", model: "Iota DLS", since: (2020, 5, 1), until: Some((2023, 2, 28)),
        cost: 4600, cost_currency: "CHF", source: "Händler", hikeandfly: false,
        serial_number: "IDLS-25-2003-457", size: "25", color: "Petrol",
        certification: GliderCertification::EnB, weight_range: "75-95 kg", year_of_manufacture: 2020,
        prior: None,
    },
    GliderDef {
        manufacturer: "Niviuk", model: "Klimber 3P", since: (2023, 3, 1), until: None,
        cost: 5900, cost_currency: "CHF", source: "Händler", hikeandfly: false,
        serial_number: "NK3P-22-0231-0094", size: "22", color: "Gelb / Schwarz",
        certification: GliderCertification::EnD, weight_range: "75-92 kg", year_of_manufacture: 2023,
        prior: None,
    },
    GliderDef {
        manufacturer: "Advance", model: "Pi 3", since: (2019, 6, 1), until: None,
        cost: 3500, cost_currency: "EUR", source: "Testival", hikeandfly: true,
        serial_number: "PI3-23-1810-772", size: "23", color: "Weiss / Grün",
        certification: GliderCertification::EnB, weight_range: "60-90 kg", year_of_manufacture: 2018,
        prior: Some((12, 6)),
    },
];

/// Glider events: (glider model, type, date, performed by, cost, notes,
/// counts for next inspection, months and flight hours until the next
/// inspection)
type GliderEventDef = (
    &'static str,
    GliderEventType,
    (i16, i8, i8),
    Option<&'static str>,
    Option<i32>,
    Option<&'static str>,
    bool,
    Option<i32>,
    Option<i32>,
);
const GLIDER_EVENTS: &[GliderEventDef] = &[
    // Retired glider: an old official inspection that no longer matters
    (
        "Alpha 7",
        GliderEventType::OfficialInspection,
        (2016, 4, 15),
        Some("Para-Check Bern"),
        Some(180),
        None,
        false,
        Some(24),
        None,
    ),
    // Retired glider with an incident, the resulting repair and a later inspection
    (
        "Rush 5",
        GliderEventType::TreeLanding,
        (2018, 8, 12),
        None,
        None,
        Some("Beim Toplanden in einer Tanne hängen geblieben."),
        false,
        None,
        None,
    ),
    (
        "Rush 5",
        GliderEventType::Repair,
        (2018, 8, 25),
        Some("Flugschule Interlaken"),
        Some(60),
        Some("Zwei Stammleinen ersetzt."),
        false,
        None,
        None,
    ),
    (
        "Rush 5",
        GliderEventType::OfficialInspection,
        (2019, 5, 10),
        Some("Para-Check Bern"),
        Some(200),
        None,
        false,
        Some(24),
        Some(150),
    ),
    (
        "Iota DLS",
        GliderEventType::SelfInspection,
        (2022, 3, 20),
        None,
        None,
        Some("Leinen und Tuch nach der Winterpause kontrolliert."),
        false,
        None,
        None,
    ),
    // Current glider: a marked professional inspection supersedes the official
    // one, and both its calendar and total-hours thresholds are reached. The
    // unmarked professional inspection does not affect it.
    (
        "Klimber 3P",
        GliderEventType::OfficialInspection,
        (2024, 3, 15),
        Some("Para-Check Bern"),
        Some(220),
        None,
        false,
        Some(24),
        Some(150),
    ),
    (
        "Klimber 3P",
        GliderEventType::ProfessionalInspection,
        (2025, 4, 10),
        Some("Flugschule Interlaken"),
        Some(150),
        Some("Nach Ablauf der Garantie."),
        true,
        Some(12),
        Some(50),
    ),
    (
        "Klimber 3P",
        GliderEventType::ProfessionalInspection,
        (2025, 9, 1),
        Some("Flugschule Interlaken"),
        None,
        Some("Porositätsmessung nach einem Flug im Regen."),
        false,
        None,
        None,
    ),
    (
        "Klimber 3P",
        GliderEventType::SelfInspection,
        (2026, 3, 1),
        None,
        None,
        None,
        false,
        None,
        None,
    ),
    // Any other event: no next-inspection thresholds
    (
        "Klimber 3P",
        GliderEventType::Other,
        (2023, 3, 5),
        None,
        None,
        Some("SHV-Nummer auf dem Flügel angebracht."),
        false,
        None,
        None,
    ),
    // Another incident, without performer or cost
    (
        "Pi 3",
        GliderEventType::OtherIncident,
        (2025, 8, 20),
        None,
        None,
        Some("Grosser Klapper im Lee, nach rund 50 m Höhenverlust wieder geöffnet."),
        false,
        None,
        None,
    ),
    // Hike & fly glider: neither threshold is reached yet
    (
        "Pi 3",
        GliderEventType::OfficialInspection,
        (2025, 6, 1),
        Some("Advance Service Center"),
        Some(190),
        None,
        false,
        Some(36),
        Some(100),
    ),
];

/// Period covered by the generated flights (fixed for deterministic output)
const START: (i16, i8, i8) = (2015, 4, 20);
const END: (i16, i8, i8) = (2026, 10, 31);
/// Relative number of flying days per year. Includes edge cases for the
/// yearly stats: a very busy year, a year without flights and a sparse year.
const YEAR_WEIGHTS: &[(i32, u32)] = &[
    (2015, 10),
    (2016, 22),
    (2017, 28),
    (2018, 32),
    (2019, 65), // Very busy year
    (2020, 30),
    (2021, 0), // Injury, no flights at all
    (2022, 2), // Comeback, only a few flights
    (2023, 30),
    (2024, 27),
    (2025, 30),
    (2026, 26),
];
const MONTH_WEIGHTS: [u32; 12] = [1, 1, 3, 5, 7, 9, 10, 9, 7, 4, 1, 1];

const COMMENTS: &[&str] = &[
    "Schöner Abendflug, ruhige Luft.",
    "Thermik zäh, nur kurz oben geblieben.",
    "Bise, ziemlich turbulent beim Start.",
    "Top Tag! Wolkenbasis bei 3200 m.",
    "Start abgebrochen, zweiter Versuch hat geklappt.",
    "Toplanding geübt.",
    "Mit Kollegen geflogen, viel Verkehr am Startplatz.",
    "SIV-Manöver über dem See geübt.",
    "Landung etwas hart, Wind hat gedreht.",
    "Smooth soaring along the ridge.",
    "Overdeveloped in the afternoon, landed early.",
    "Aufstieg 2.5 h.\n\nStart ab Gipfel bei leichtem Gegenwind, ruhiger Abgleiter.",
];

/// 2x2 pixel RGB PNG (8 bit): red and green on top, blue and yellow below.
///
/// Generated once with a throwaway Python script (zlib and struct) and
/// embedded here, so that the seed needs no image tooling.
const SEED_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00,
    0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfd, 0xd4, 0x9a, 0x73, 0x00,
    0x00, 0x00, 0x14, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xf8, 0xcf, 0xc0, 0xc0, 0x00, 0xc2, 0x0c,
    0xff, 0xff, 0xff, 0x67, 0x00, 0x00, 0x1e, 0xef, 0x04, 0xfc, 0x73, 0x1c, 0x53, 0xcc, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Build a minimal one-page PDF containing the text "Inspection report".
fn seed_pdf() -> Vec<u8> {
    let content = "BT /F1 24 Tf 72 700 Td (Inspection report) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
    }
    let xref_offset = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF",
        objects.len() + 1
    ));
    pdf.into_bytes()
}

fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let force = env::args().any(|arg| arg == "--force");
    let database_url = env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    if !force && !is_local_database(&database_url) {
        bail!("Refusing to seed a non-local database (pass --force to override)");
    }

    println!("Running database migrations...");
    migrate::run_migrations().map_err(anyhow::Error::msg)?;

    let mut conn = PgConnection::establish(&database_url).context("Could not connect to database")?;
    let flight_count = conn.transaction::<_, anyhow::Error, _>(seed)?;

    println!("Created user '{USERNAME}' (password '{PASSWORD}') with {flight_count} flights");
    Ok(())
}

/// Return whether the database URL points to a local server (or a local socket).
fn is_local_database(url: &str) -> bool {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host_and_path = without_scheme
        .rsplit_once('@')
        .map_or(without_scheme, |(_, rest)| rest);
    let host_and_port = host_and_path.split(['/', '?']).next().unwrap_or("");
    let host = match host_and_port.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next().unwrap_or(""),
        None => host_and_port.split(':').next().unwrap_or(""),
    };
    matches!(host, "" | "localhost" | "127.0.0.1" | "::1")
}

fn seed(conn: &mut PgConnection) -> Result<usize> {
    let mut rng = ChaCha8Rng::seed_from_u64(RNG_SEED);

    // Recreate user (deletes cascade to gliders, glider events and their documents, locations and flights)
    diesel::delete(users::table.filter(users::username.eq(USERNAME))).execute(conn)?;
    let user = data::create_user(conn, USERNAME, EMAIL, PASSWORD, false);
    data::update_default_currency(conn, &user, DEFAULT_CURRENCY)?;

    // Gliders
    let mut gliders = Vec::new();
    let mut glider_ids = HashMap::new();
    for def in GLIDERS {
        let since = date(def.since);
        let until = def.until.map(date);
        let glider = data::create_glider(
            conn,
            NewGlider {
                user_id: user.id,
                manufacturer: def.manufacturer.into(),
                model: def.model.into(),
                since: Some(since),
                until,
                source: Some(def.source.into()),
                cost: Some(def.cost),
                cost_currency: Some(def.cost_currency.into()),
                comment: None,
                serial_number: Some(def.serial_number.into()),
                size: Some(def.size.into()),
                color: Some(def.color.into()),
                certification: Some(def.certification),
                weight_range: Some(def.weight_range.into()),
                year_of_manufacture: Some(def.year_of_manufacture),
                prior_flights: def.prior.map(|(flights, _)| flights),
                prior_hours: def.prior.map(|(_, hours)| hours),
            },
        )?;
        gliders.push((glider.id, since, until, def.hikeandfly));
        glider_ids.insert(def.model, glider.id);
    }

    // Glider events
    for &(model, event_type, event_date, performed_by, cost, notes, counts, months, hours) in GLIDER_EVENTS {
        let event = data::create_glider_event(
            conn,
            &NewGliderEvent {
                glider_id: glider_ids[model],
                event_type,
                event_date: date(event_date),
                performed_by: performed_by.map(Into::into),
                cost,
                cost_currency: cost.map(|_| DEFAULT_CURRENCY.into()),
                notes: notes.map(Into::into),
                flight_id: None,
                counts_for_next_inspection: counts,
                next_inspection_months: months,
                next_inspection_hours: hours,
            },
        )?;

        // Attach demo documents to selected events
        let document = match (model, event_date) {
            ("Klimber 3P", (2024, 3, 15)) => Some(("inspection-report.pdf", seed_pdf())),
            ("Rush 5", (2018, 8, 25)) => Some(("repair-photo.png", SEED_PNG.to_vec())),
            _ => None,
        };
        if let Some((filename, bytes)) = document {
            let content_type = detect_document_type(&bytes)
                .with_context(|| format!("Seed document {filename} has an unknown type"))?;
            data::create_glider_event_document(
                conn,
                &NewGliderEventDocument {
                    glider_event_id: event.id,
                    filename: filename.into(),
                    content_type,
                    size_bytes: i32::try_from(bytes.len())?,
                    data: bytes,
                },
            )
            .map_err(|e| anyhow::anyhow!("Could not create seed document {filename}: {e:?}"))?;
        }
    }

    // Locations
    let mut location_ids = HashMap::new();
    for &(key, name, country, elevation, coords) in SITES {
        let location = data::create_location(
            conn,
            NewLocation {
                name: name.into(),
                country: country.into(),
                elevation,
                user_id: user.id,
                geog: coords.map(|(lat, lon)| Point {
                    x: lon,
                    y: lat,
                    srid: None,
                }),
            },
        );
        location_ids.insert(key, location.id);
    }

    // Flights
    let flights = generate_flights(&mut rng, user.id, &gliders, &location_ids);
    data::create_flights(conn, &flights)?;
    let (current_glider_id, ..) = gliders
        .iter()
        .find(|(.., until, hf)| until.is_none() && !hf)
        .unwrap();
    data::update_user_last_glider(conn, &user, *current_glider_id);

    Ok(flights.len())
}

fn generate_flights(
    rng: &mut ChaCha8Rng,
    user_id: i32,
    gliders: &[(i32, civil::Date, Option<civil::Date>, bool)],
    location_ids: &HashMap<&str, i32>,
) -> Vec<NewFlight> {
    // Plan distinct flying days (launch site and 1-3 flights each) until the
    // flight count is reached, then generate the flights in chronological order
    let launch_weights: Vec<_> = LAUNCHES.iter().map(|launch| (launch, launch.weight)).collect();
    let mut planned = 0;
    let mut days: Vec<(civil::Date, &Launch, usize)> = Vec::new();
    while planned < FLIGHT_COUNT {
        let day = random_flying_day(rng);
        if days.iter().any(|(planned_day, ..)| *planned_day == day) {
            continue;
        }
        let launch = *weighted(rng, &launch_weights);
        let flights_today = if launch.hikeandfly {
            1
        } else {
            *weighted(rng, &[(1, 70), (2, 22), (3, 8)])
        };
        let flights_today = flights_today.min(FLIGHT_COUNT - planned);
        planned += flights_today;
        days.push((day, launch, flights_today));
    }
    days.sort_by_key(|(day, ..)| *day);

    let mut flights = Vec::with_capacity(FLIGHT_COUNT);
    for (day, launch, flights_today) in days {
        // Local time (CEST in summer, CET in winter) converted to UTC
        let utc_offset_hours = if (4..=10).contains(&day.month()) { 2 } else { 1 };
        let first_launch = civil::Time::new(
            rng.random_range(10..=15_u32) as i8,
            rng.random_range(0..60_u32) as i8,
            0,
            0,
        )
        .expect("invalid time");
        let mut launch_time =
            utc_timestamp(day.to_datetime(first_launch)) - SignedDuration::from_hours(utc_offset_hours);

        for _ in 0..flights_today {
            let (flight, landing_time) =
                generate_flight(rng, user_id, day, launch, launch_time, gliders, location_ids);
            launch_time = landing_time + SignedDuration::from_mins(rng.random_range(30..=90));
            flights.push(flight);
        }
    }

    // Number flights chronologically, leave a few unnumbered
    for (i, flight) in flights.iter_mut().enumerate() {
        flight.number = if rng.random_bool(0.01) {
            None
        } else {
            Some(i as i32 + 1)
        };
    }
    flights
}

fn generate_flight(
    rng: &mut ChaCha8Rng,
    user_id: i32,
    day: civil::Date,
    launch: &Launch,
    launch_time: Timestamp,
    gliders: &[(i32, civil::Date, Option<civil::Date>, bool)],
    location_ids: &HashMap<&str, i32>,
) -> (NewFlight, Timestamp) {
    let early_years = day.year() <= 2016;

    // Duration and distance: mostly short flights, some long cross-country flights
    let is_xc = rng.random_bool(launch.xc);
    let minutes = if launch.hikeandfly {
        rng.random_range(8..=30)
    } else if is_xc {
        60 + (rng.random::<f64>().powf(1.5) * 300.0) as i64
    } else {
        6 + (rng.random::<f64>().powi(2) * 55.0) as i64
    };
    let speed_kmh = if is_xc {
        rng.random_range(12.0..22.0)
    } else {
        rng.random_range(6.0..16.0)
    };
    let track_distance = round2((minutes as f64 / 60.0 * speed_kmh).max(0.5));

    // Landing: XC flights sometimes end in an unnamed outlanding field
    let outlanding = is_xc && rng.random_bool(0.35);
    let landing_at = if outlanding {
        None
    } else {
        Some(location_ids[*weighted(rng, launch.landings)])
    };

    // Glider active on that day (hike & fly glider for hike & fly flights)
    let active = |hf: bool| {
        gliders
            .iter()
            .find(|(_, since, until, ghf)| {
                *ghf == hf && *since <= day && until.is_none_or(|until| day <= until)
            })
            .map(|(id, ..)| *id)
    };
    let glider_id = if rng.random_bool(0.02) {
        None
    } else if launch.hikeandfly {
        active(true).or_else(|| active(false))
    } else {
        active(false)
    };

    // XContest
    let (xcontest_tracktype, xcontest_distance, xcontest_url) =
        if is_xc && !early_years && rng.random_bool(0.7) {
            let tracktype = *weighted(
                rng,
                &[("free_flight", 6), ("flat_triangle", 3), ("fai_triangle", 1)],
            );
            let distance = round2(track_distance * rng.random_range(0.35..0.75));
            let url = format!(
                "https://www.xcontest.org/world/en/flights/detail:{USERNAME}/{}/{}",
                day.strftime("%-d.%-m.%Y"),
                launch_time.strftime("%H:%M"),
            );
            (Some(tracktype.to_string()), Some(distance), Some(url))
        } else {
            (None, None, None)
        };

    // Some flights were logged without times (or with only one of them) or
    // without GPS data. Weights per 300 flights: 10% (early years) or 4% (later)
    // have incomplete times, split evenly between date only, launch only and
    // landing only.
    let partial_weight = if early_years { 10 } else { 4 };
    let (has_launch_time, has_landing_time) = *weighted(
        rng,
        &[
            ((true, true), 300 - 3 * partial_weight),
            ((false, false), partial_weight),
            ((true, false), partial_weight),
            ((false, true), partial_weight),
        ],
    );
    let has_track = !rng.random_bool(if early_years { 0.15 } else { 0.05 });

    // Without a launch time, the landing must be on the launch date (UTC)
    let landing_time = launch_time + SignedDuration::from_mins(minutes);
    let has_landing_time =
        has_landing_time && (has_launch_time || utc_date(landing_time) == utc_date(launch_time));

    let comment = if outlanding {
        Some("Aussenlandung auf einer Wiese.".to_string())
    } else if rng.random_bool(0.25) {
        COMMENTS.choose(rng).map(|comment| comment.to_string())
    } else {
        None
    };

    let flight = NewFlight {
        number: None,
        user_id,
        glider_id,
        launch_at: Some(location_ids[launch.site]),
        landing_at,
        launch_date: Some(utc_date(launch_time)),
        launch_time: has_launch_time.then_some(launch_time),
        landing_time: has_landing_time.then_some(landing_time),
        track_distance: has_track.then_some(track_distance as f32),
        xcontest_tracktype,
        xcontest_distance: xcontest_distance.map(|d| d as f32),
        xcontest_url,
        comment,
        video_url: rng
            .random_bool(0.03)
            .then(|| format!("https://example.com/videos/{}.mp4", day.strftime("%Y-%m-%d"))),
        hikeandfly: launch.hikeandfly,
    };
    (flight, landing_time)
}

/// Random day within the seed period, weighted towards later years and summer.
fn random_flying_day(rng: &mut ChaCha8Rng) -> civil::Date {
    let months: Vec<_> = (1..=12).zip(MONTH_WEIGHTS).collect();
    loop {
        let year = *weighted(rng, YEAR_WEIGHTS);
        let month = *weighted(rng, &months);
        let Ok(day) = civil::Date::new(year as i16, month as i8, rng.random_range(1..=31_u32) as i8) else {
            continue;
        };
        if day >= date(START) && day <= date(END) {
            return day;
        }
    }
}

fn date((year, month, day): (i16, i8, i8)) -> civil::Date {
    civil::Date::new(year, month, day).expect("Invalid date")
}

/// Round to two decimal places
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Pick an item according to its relative weight.
fn weighted<'a, T>(rng: &mut ChaCha8Rng, items: &'a [(T, u32)]) -> &'a T {
    &items
        .choose_weighted(rng, |(_, weight)| *weight)
        .expect("Invalid weights")
        .0
}

#[cfg(test)]
mod tests {
    use flugbuech_api::{glider_event_documents::detect_document_type, models::DocumentContentType};

    use super::{is_local_database, seed_pdf, SEED_PNG};

    #[test]
    fn seed_documents_are_valid() {
        assert!(SEED_PNG.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(detect_document_type(SEED_PNG), Some(DocumentContentType::Png));
        let pdf = seed_pdf();
        assert_eq!(detect_document_type(&pdf), Some(DocumentContentType::Pdf));
        assert!(pdf.ends_with(b"%%EOF"));
    }

    #[test]
    fn local_database_detection() {
        assert!(is_local_database("postgres://flugbuech:pw@localhost/flugbuech"));
        assert!(is_local_database("postgres://localhost:5432/flugbuech"));
        assert!(is_local_database("postgres://user@127.0.0.1/db"));
        assert!(is_local_database("postgres://user@[::1]:5432/db"));
        assert!(is_local_database(
            "postgres:///flugbuech?host=/var/run/postgresql"
        ));
        assert!(!is_local_database("postgres://flugbuech@db/flugbuech"));
        assert!(!is_local_database("postgres://user:p@ss@db.example.com:5432/db"));
    }
}
