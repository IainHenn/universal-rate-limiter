use anyhow::{Context, bail};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .context("DATABASE_URL must be set")?;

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
            port,
        })
    }
}
