use anyhow::{Context, bail};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .context("DATABASE_URL must be set")?;

        let redis_url = match std::env::var("REDIS_URL") {
            Ok(value) if !value.is_empty() => value,
            _ => "redis://127.0.0.1:6379/".to_string(),
        };

        let port = match std::env::var("PORT") {
            Ok(value) => value
                .parse()
                .context("PORT must be a valid u16")?,
            Err(_) => 8080,
        };

        if database_url.is_empty() {
            bail!("DATABASE_URL must not be empty");
        }

        Ok(Self {
            database_url,
            redis_url,
            port,
        })
    }
}
