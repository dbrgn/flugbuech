//! Database migrations and extension upgrades, run on startup.

use std::env;

use diesel::{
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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::test_utils;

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
}
