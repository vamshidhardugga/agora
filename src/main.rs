use std::{
    io::{IsTerminal, stdout},
    process::ExitCode,
};

use agora::{config::Config, run};
use clap::Parser;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> ExitCode {
    let config = Config::parse();
    init_logging(config.log_level);
    tracing::info!("starting version {}", env!("CARGO_PKG_VERSION"));
    match run(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn init_logging(level: LevelFilter) {
    let filter = Targets::new()
        .with_targets([("agora", level), ("tower_http", level)])
        .with_default(level.min(LevelFilter::WARN));
    tracing_subscriber::registry()
        .with(fmt::layer().with_ansi(stdout().is_terminal()))
        .with(filter)
        .init();
}
