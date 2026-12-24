use clap::{
    Parser,
    builder::{NonEmptyStringValueParser, TypedValueParser},
};
use tracing::level_filters::LevelFilter;

#[derive(Parser)]
#[command(version, about, long_about = None)]
pub struct Config {
    #[arg(long, env, value_parser = NonEmptyStringValueParser::new().try_map(|level| level.parse::<LevelFilter>()))]
    pub log_level: LevelFilter,
    #[arg(long, env)]
    pub port: u16,
    #[arg(long, env, value_parser = NonEmptyStringValueParser::new())]
    pub postgres_user: String,
    #[arg(long, env, hide_env_values = true, value_parser = NonEmptyStringValueParser::new())]
    pub postgres_password: String,
    #[arg(long, env, value_parser = NonEmptyStringValueParser::new())]
    pub postgres_host: String,
    #[arg(long, env)]
    pub postgres_port: u16,
    #[arg(long, env, value_parser = NonEmptyStringValueParser::new())]
    pub postgres_db: String,
}
