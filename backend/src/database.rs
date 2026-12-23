use serde::Serialize;
use sqlx::{PgPool, postgres::PgPoolOptions};

#[derive(Clone)]
pub struct Database {
    pool: Option<PgPool>,
    configuration_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DatabaseHealth {
    pub configured: bool,
    pub connected: bool,
    pub status: &'static str,
}

impl Database {
    pub fn from_database_url(database_url: Option<&str>) -> Self {
        let Some(database_url) = database_url else {
            return Self {
                pool: None,
                configuration_error: None,
            };
        };

        match PgPoolOptions::new()
            .min_connections(0)
            .max_connections(5)
            .connect_lazy(database_url)
        {
            Ok(pool) => Self {
                pool: Some(pool),
                configuration_error: None,
            },
            Err(error) => Self {
                pool: None,
                configuration_error: Some(error.to_string()),
            },
        }
    }

    pub fn is_configured(&self) -> bool {
        self.pool.is_some() || self.configuration_error.is_some()
    }

    pub async fn health(&self) -> DatabaseHealth {
        let Some(pool) = &self.pool else {
            let status = if self.configuration_error.is_some() {
                "invalid"
            } else {
                "not_configured"
            };

            return DatabaseHealth {
                configured: self.is_configured(),
                connected: false,
                status,
            };
        };

        // Bound the probe: an unreachable database must answer
        // "unavailable" quickly instead of hanging until the request
        // timeout (10s) cuts it off.
        let probe = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(pool),
        )
        .await;

        match probe {
            Ok(Ok(_)) => DatabaseHealth {
                configured: true,
                connected: true,
                status: "connected",
            },
            _ => DatabaseHealth {
                configured: true,
                connected: false,
                status: "unavailable",
            },
        }
    }
}
