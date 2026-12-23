use anyhow::{Context, Result};
use clap::{Arg, ArgAction, Command};
use flugbuech_api::{
    auth, cors, csv, data, flights, glider_event_documents, glider_events, gliders, locations, migrate,
    process_igc, profile, stats, Config, DESCRIPTION, NAME, VERSION,
};
use rocket::{catch, catchers, get, request::Request, routes};

// Index

#[get("/")]
async fn index() -> String {
    format!("{NAME} {VERSION}: https://github.com/dbrgn/flugbuech/")
}

// Handle missing DB

#[catch(503)]
fn service_not_available(_req: &Request) -> &'static str {
    "Service is not available. (Is the database up?)"
}

// Main

#[rocket::main]
async fn main() -> Result<()> {
    // Load env
    let _ = dotenvy::dotenv();

    // Parse args
    let args = Command::new(NAME)
        .about(DESCRIPTION)
        .version(VERSION)
        .arg(
            Arg::new("migrate")
                .long("migrate")
                .action(ArgAction::SetTrue)
                .help("Run database migrations before starting"),
        )
        .get_matches();

    // Decide whether migrations should be run
    let migrate = args.get_flag("migrate");
    if migrate {
        println!("Running database migrations...");
        migrate::run_migrations().unwrap();
    }

    // Initialize application
    let app = rocket::build();

    // Extract additional config values
    let figment = app.figment();
    let config: Config = figment.extract().context("Could not extract config")?;

    // Attach fairings
    let app = app
        .attach(data::Database::fairing())
        .attach(cors::Cors::from_config(config.cors_allow_origin.as_deref()));

    // Register custom error catchers
    let app = app.register("/", catchers![service_not_available]);

    // Attach routes
    let app = app
        // API routes
        .mount(
            "/api/v1/",
            [
                routes![index],
                auth::api_routes(),
                profile::api_routes(),
                stats::api_routes(),
                locations::api_routes(),
                glider_events::api_routes(),
                glider_event_documents::api_routes(),
                gliders::api_routes(),
                flights::api_routes(),
                process_igc::api_routes(),
                csv::api_routes(),
            ]
            .concat(),
        );

    // Launch app
    app.ignite()
        .await
        .context("Could not ignite app")?
        .launch()
        .await
        .context("Could not launch app")?;
    Ok(())
}
