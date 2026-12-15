//! HTTP routes. Adapters are wired in `main.rs`.
#![forbid(unsafe_code)]

use axum::routing::get;
use axum::Router;

pub fn app() -> Router {
    Router::new().route("/health", get(health))
}

async fn health() -> &'static str {
    "ok"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn answers_the_health_check() {
        assert_eq!(health().await, "ok");
    }
}
