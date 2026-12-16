//! Database migrations and extension upgrades, run on startup.

use std::env;

use diesel::{
    connection::SimpleConnection,
    prelude::*,
    sql_query,
    sql_types::{Nullable, Text},
    PgConnection,
};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, HarnessWithOutput, MigrationHarness};

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!();

/// Run migrations on the database indicated with `DATABASE_URL`.
pub fn run_migrations() -> Result<(), String> {
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    match PgConnection::establish(&database_url) {
        Ok(mut conn) => {
            HarnessWithOutput::write_to_stdout(&mut conn)
                .run_pending_migrations(MIGRATIONS)
                .map_err(|e| format!("Could not run migrations: {}", e))?;
            upgrade_postgis(&mut conn);
            refresh_collation_version(&mut conn);
            Ok(())
        }
        Err(e) => Err(format!("Could not connect to database: {}", e)),
    }
}

/// What to do with the installed PostGIS extension.
#[derive(Debug, PartialEq)]
enum PostgisUpgrade {
    /// The installed version is the default version provided by the server
    UpToDate,
    /// A newer version with the same major version is available
    Upgrade,
    /// The available version has a different major version, which may require
    /// manual upgrade steps
    MajorVersionChange,
}

/// Decide whether the PostGIS extension can be upgraded automatically.
fn postgis_upgrade_action(installed: &str, available: &str) -> PostgisUpgrade {
    if installed == available {
        return PostgisUpgrade::UpToDate;
    }
    let major = |version: &str| version.split('.').next().unwrap_or_default().to_owned();
    if major(installed) != major(available) {
        return PostgisUpgrade::MajorVersionChange;
    }
    PostgisUpgrade::Upgrade
}

#[derive(QueryableByName)]
struct PostgisVersions {
    #[diesel(sql_type = Nullable<Text>)]
    installed_version: Option<String>,
    #[diesel(sql_type = Text)]
    default_version: String,
}

/// Upgrade the PostGIS extension if the database server provides a newer
/// version with the same major version, e.g. after updating the PostGIS
/// Docker image.
///
/// Failures are reported as warnings only, since the app works with an
/// outdated extension (and upgrading requires superuser or owner privileges).
fn upgrade_postgis(conn: &mut PgConnection) {
    let versions = sql_query(
        "SELECT installed_version, default_version FROM pg_available_extensions WHERE name = 'postgis'",
    )
    .get_result::<PostgisVersions>(conn);
    let (installed, available) = match versions {
        Ok(PostgisVersions {
            installed_version: Some(installed),
            default_version,
        }) => (installed, default_version),
        Ok(_) => {
            eprintln!("   >> Warning: PostGIS extension is not installed, not upgrading it");
            return;
        }
        Err(e) => {
            eprintln!("   >> Warning: Could not query PostGIS extension version: {}", e);
            return;
        }
    };

    match postgis_upgrade_action(&installed, &available) {
        PostgisUpgrade::UpToDate => println!("   >> Found PostGIS {installed}, no upgrade needed"),
        PostgisUpgrade::MajorVersionChange => eprintln!(
            "   >> Warning: PostGIS {} is installed, but the database server provides {}. \
             Major version upgrades must be done manually.",
            installed, available
        ),
        PostgisUpgrade::Upgrade => {
            println!("   >> Upgrading PostGIS extension from {installed} to {available}...");
            if let Err(e) = sql_query("ALTER EXTENSION postgis UPDATE").execute(conn) {
                eprintln!("   >> Warning: Could not upgrade PostGIS extension: {e}");
            }
        }
    }
}

#[derive(QueryableByName)]
struct CollationVersions {
    #[diesel(sql_type = Text)]
    database: String,
    #[diesel(sql_type = Nullable<Text>)]
    recorded_version: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    actual_version: Option<String>,
}

/// Rebuild indexes and record the new collation version if the operating
/// system's collation library (usually glibc) changed since the database was
/// created, e.g. after updating the PostGIS Docker image to a newer base
/// image. Changed sort orders can otherwise silently corrupt text indexes.
///
/// Failures are reported as warnings only (like for the PostGIS upgrade).
fn refresh_collation_version(conn: &mut PgConnection) {
    let versions = sql_query(
        "SELECT quote_ident(datname) AS database, \
                datcollversion AS recorded_version, \
                pg_database_collation_actual_version(oid) AS actual_version \
         FROM pg_database WHERE datname = current_database()",
    )
    .get_result::<CollationVersions>(conn);
    let versions = match versions {
        Ok(versions) => versions,
        Err(e) => {
            eprintln!("   >> Warning: Could not query database collation version: {e}");
            return;
        }
    };

    // Versions are NULL for collations without versioning (e.g. "C")
    let (Some(recorded), Some(actual)) = (versions.recorded_version, versions.actual_version) else {
        return;
    };
    if recorded == actual {
        return;
    }

    println!("   >> Collation version changed from {recorded} to {actual}, reindexing database...");
    // Use the simple query protocol, REINDEX DATABASE must not run in a
    // transaction block
    if let Err(e) = conn.batch_execute("REINDEX DATABASE") {
        eprintln!("   >> Warning: Could not reindex database: {e}");
        return;
    }
    let refresh = format!("ALTER DATABASE {} REFRESH COLLATION VERSION", versions.database);
    if let Err(e) = conn.batch_execute(&refresh) {
        eprintln!("   >> Warning: Could not refresh database collation version: {e}");
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::{data, test_utils};

    use super::*;

    #[rstest]
    #[case("3.7.0", "3.7.0", PostgisUpgrade::UpToDate)]
    #[case("3.5.2", "3.7.0", PostgisUpgrade::Upgrade)]
    #[case("3.7.0", "3.7.1", PostgisUpgrade::Upgrade)]
    #[case("2.5.5", "3.7.0", PostgisUpgrade::MajorVersionChange)]
    #[case("3.7.0", "4.0.0", PostgisUpgrade::MajorVersionChange)]
    fn postgis_upgrade_decision(
        #[case] installed: &str,
        #[case] available: &str,
        #[case] expected: PostgisUpgrade,
    ) {
        assert_eq!(postgis_upgrade_action(installed, available), expected);
    }

    /// Values after jiff's range are moved to the year 9999, times that still
    /// don't fit are cleared.
    #[test]
    fn clamp_out_of_range_dates() {
        let ctx = test_utils::DbTestContext::new();
        let mut conn = ctx.force_get_conn();
        let user = &ctx.testuser1.user;
        conn.batch_execute(&format!(
            "INSERT INTO flights (user_id, number, launch_date, launch_time, landing_time) VALUES
                ({id}, 1, '9999-12-30', '9999-12-30 21:00Z', '9999-12-30 22:00Z'),
                ({id}, 2, '9999-12-30', '9999-12-30 21:00Z', '9999-12-31 09:00Z'),
                ({id}, 3, '9999-12-31', '9999-12-31 10:00Z', '9999-12-31 11:00Z'),
                ({id}, 4, '10000-01-01', NULL, NULL),
                ({id}, 5, '12024-05-01', '12024-05-01 10:00Z', '12024-05-01 11:30Z'),
                ({id}, 6, '12024-05-01', NULL, '12024-05-01 11:30Z'),
                ({id}, 7, '12024-02-29', '12024-02-29 23:00Z', '12024-03-01 01:00Z'),
                ({id}, 8, '12024-12-31', '12024-12-31 10:00Z', NULL);
             INSERT INTO gliders (user_id, manufacturer, model, since, until) VALUES
                ({id}, 'A', '1', '9999-12-31', '9999-12-31'),
                ({id}, 'B', '2', '10000-01-01', '10000-01-01');",
            id = user.id
        ))
        .unwrap();

        conn.batch_execute(include_str!(
            "../migrations/2026-12-16-000000_clamp-out-of-range-dates/up.sql"
        ))
        .unwrap();

        let ts = |s: &str| Some(s.parse::<jiff::Timestamp>().unwrap());
        let flights = data::get_flights_for_user(&mut conn, user);
        let flight = |number| {
            let f = flights.iter().find(|f| f.number == Some(number)).unwrap();
            (
                f.launch_date.map(|d| d.to_string()),
                f.launch_time,
                f.landing_time,
            )
        };
        let date = |s: &str| Some(s.to_owned());
        assert_eq!(
            flight(1),
            (
                date("9999-12-30"),
                ts("9999-12-30T21:00Z"),
                ts("9999-12-30T22:00Z")
            )
        );
        assert_eq!(flight(2), (date("9999-12-30"), ts("9999-12-30T21:00Z"), None));
        assert_eq!(flight(3), (date("9999-12-31"), None, None));
        assert_eq!(flight(4), (date("9999-01-01"), None, None));
        assert_eq!(
            flight(5),
            (
                date("9999-05-01"),
                ts("9999-05-01T10:00Z"),
                ts("9999-05-01T11:30Z")
            )
        );
        assert_eq!(flight(6), (date("9999-05-01"), None, ts("9999-05-01T11:30Z")));
        assert_eq!(
            flight(7),
            (
                date("9999-02-28"),
                ts("9999-02-28T23:00Z"),
                ts("9999-03-01T01:00Z")
            )
        );
        assert_eq!(flight(8), (date("9999-12-31"), None, None));

        let mut gliders = data::get_gliders_for_user(&mut conn, user);
        gliders.sort_by(|a, b| a.manufacturer.cmp(&b.manufacturer));
        let dates: Vec<_> = gliders
            .iter()
            .map(|g| (g.since.map(|d| d.to_string()), g.until.map(|d| d.to_string())))
            .collect();
        assert_eq!(
            dates,
            vec![
                (date("9999-12-31"), date("9999-12-31")),
                (date("9999-01-01"), date("9999-01-01"))
            ]
        );
    }

    #[test]
    fn upgrade_postgis_leaves_extension_up_to_date() {
        let ctx = test_utils::DbTestContext::new();
        let mut conn = ctx.force_get_conn();
        upgrade_postgis(&mut conn);
        let versions = sql_query(
            "SELECT installed_version, default_version FROM pg_available_extensions WHERE name = 'postgis'",
        )
        .get_result::<PostgisVersions>(&mut *conn)
        .unwrap();
        assert_eq!(versions.installed_version, Some(versions.default_version));
    }

    #[test]
    fn refresh_collation_version_is_noop_without_mismatch() {
        let ctx = test_utils::DbTestContext::new();
        let mut conn = ctx.force_get_conn();
        refresh_collation_version(&mut conn);
        let versions = sql_query(
            "SELECT datname AS database, \
                    datcollversion AS recorded_version, \
                    pg_database_collation_actual_version(oid) AS actual_version \
             FROM pg_database WHERE datname = current_database()",
        )
        .get_result::<CollationVersions>(&mut *conn)
        .unwrap();
        assert_eq!(versions.recorded_version, versions.actual_version);
    }
}
