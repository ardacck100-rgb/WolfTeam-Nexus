//! `WolfTeam` Nexus entry point: logging, configuration, runtime, database and
//! window bootstrap.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use anyhow::Context as _;
use tracing_subscriber::EnvFilter;
use wolfteam_nexus::app::{Bootstrap, NexusApp, Route};
use wolfteam_nexus::config::{AppConfig, AppPaths};
use wolfteam_nexus::database::Database;
use wolfteam_nexus::modules::companion::catalog;
use wolfteam_nexus::network::HttpClient;

const USAGE: &str =
    "Usage: wolfteam-nexus [--page dashboard|companion|aim|social|stats|profile|settings]";

/// Parses command-line arguments. Returns the start page.
fn parse_args() -> anyhow::Result<Option<Route>> {
    let mut args = std::env::args().skip(1);
    let mut start = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--page" => {
                let name = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--page needs a value\n{USAGE}"))?;
                start = Some(
                    Route::from_cli(&name)
                        .ok_or_else(|| anyhow::anyhow!("unknown page {name:?}\n{USAGE}"))?,
                );
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("wolfteam-nexus {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            other => anyhow::bail!("unknown argument {other:?}\n{USAGE}"),
        }
    }
    Ok(start)
}

fn main() -> anyhow::Result<()> {
    let start_route = parse_args()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .with_target(false)
        .init();

    let paths = AppPaths::resolve().context("resolving application directories")?;
    paths
        .ensure_dirs()
        .with_context(|| format!("creating {}", paths.data_dir.display()))?;
    tracing::info!(data = %paths.data_dir.display(), "starting WolfTeam Nexus");

    let mut startup_notice = None;
    let config = AppConfig::load(&paths.config_file).unwrap_or_else(|e| {
        tracing::warn!("config could not be read, using defaults: {e}");
        startup_notice = Some(format!("config.toml: {e}"));
        AppConfig::default()
    });

    // Two worker threads are plenty for I/O bound work and keep RAM low.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("nexus-worker")
        .enable_all()
        .build()
        .context("starting async runtime")?;

    let (db, ephemeral_db) = runtime.block_on(async {
        match Database::open(&paths.database_file()).await {
            Ok(db) => Ok::<_, anyhow::Error>((db, false)),
            Err(e) => {
                tracing::error!("database unavailable, falling back to memory: {e}");
                Ok((Database::in_memory().await?, true))
            }
        }
    })?;

    let (catalog, catalog_warnings) = catalog::load(Some(&paths.catalog_override_dir()));
    for w in &catalog_warnings {
        tracing::warn!("catalog: {w}");
    }

    let http = HttpClient::new().context("initialising HTTP client")?;

    let boot = Bootstrap {
        runtime: runtime.handle().clone(),
        db,
        ephemeral_db,
        http,
        catalog,
        catalog_warnings,
        paths,
        config,
        startup_notice,
        start_route,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WolfTeam Nexus")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(Arc::new(app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "WolfTeam Nexus",
        options,
        Box::new(move |cc| Ok(Box::new(NexusApp::new(cc, boot)))),
    )
    .map_err(|e| anyhow::anyhow!("window error: {e}"))?;

    // Give in-flight writes a moment to finish before the runtime drops.
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    Ok(())
}

/// A simple procedurally drawn window icon (orange ring on black).
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let c = (SIZE as f32 - 1.0) / 2.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let px = if d < 12.0 {
                [0xE5, 0x39, 0x35, 0xFF]
            } else if (20.0..27.0).contains(&d) {
                [0xFF, 0x7A, 0x1A, 0xFF]
            } else if d < 31.5 {
                [0x0F, 0x0F, 0x11, 0xFF]
            } else {
                [0, 0, 0, 0]
            };
            rgba.extend_from_slice(&px);
        }
    }
    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}
