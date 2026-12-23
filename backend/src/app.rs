use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;

use crate::{
    AppState,
    models::{BooksResponse, FeedResponse, HealthResponse, PublicConfigResponse},
    recommendation::{
        RecommendationEngine, demo, evaluation,
        model::{Book, Post, UserProfile},
    },
    security::{self, RateLimiter},
};

pub fn router(state: AppState) -> Router {
    router_with_limiter(state, RateLimiter::from_env())
}

/// Exposed for tests that need a deliberately tiny request budget.
fn router_with_limiter(state: AppState, limiter: RateLimiter) -> Router {
    security::apply_security_layers(routes(state), limiter)
}

fn routes(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/config", get(public_config))
        .route("/api/feed", get(feed_demo).post(feed_custom))
        .route("/api/books", get(books_demo).post(books_custom))
        .with_state(state)
}

pub fn health_router(state: AppState) -> Router {
    security::apply_security_layers(
        Router::new()
            .route("/health", get(health))
            .route("/api/health", get(health))
            .with_state(state),
        RateLimiter::from_env(),
    )
}

pub fn feed_router(state: AppState) -> Router {
    security::apply_security_layers(
        Router::new()
            .route("/feed", get(feed_demo).post(feed_custom))
            .route("/api/feed", get(feed_demo).post(feed_custom))
            .with_state(state),
        RateLimiter::from_env(),
    )
}

pub fn books_router(state: AppState) -> Router {
    security::apply_security_layers(
        Router::new()
            .route("/books", get(books_demo))
            .route("/api/books", get(books_demo).post(books_custom))
            .with_state(state),
        RateLimiter::from_env(),
    )
}

pub fn config_router(state: AppState) -> Router {
    security::apply_security_layers(
        Router::new()
            .route("/config", get(public_config))
            .route("/api/config", get(public_config))
            .with_state(state),
        RateLimiter::from_env(),
    )
}

async fn health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let database = state.database.health().await;
    let is_healthy = database.status != "invalid" && database.status != "unavailable";

    (
        if is_healthy {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(HealthResponse {
            status: if is_healthy { "ok" } else { "degraded" },
            service: "domainz-backend",
            version: env!("CARGO_PKG_VERSION"),
            database,
            ai_configured: state.ai_configured,
        }),
    )
}

async fn public_config(State(state): State<AppState>) -> Json<PublicConfigResponse> {
    Json(PublicConfigResponse {
        database_configured: state.database.is_configured(),
        ai_configured: state.ai_configured,
        features: vec!["health", "neon-ready", "feed", "books", "in-app-reader"],
    })
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn parse_limit(query: &HashMap<String, String>) -> Result<usize, crate::recommendation::RecoError> {
    match query.get("limit") {
        None => Ok(10),
        Some(raw) => match raw.parse::<usize>() {
            Ok(n) if (1..=800).contains(&n) => Ok(n),
            _ => Err(crate::recommendation::RecoError::InvalidInput(
                "limit must be between 1 and 800".into(),
            )),
        },
    }
}

/// Demo profiles are a fixed set; typos should fail loudly (422)
/// instead of silently falling back to the student profile.
fn validate_demo_profile_name(name: &str) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    if matches!(name, "student" | "researcher" | "cold") {
        Ok(())
    } else {
        Err(reco_error(crate::recommendation::RecoError::InvalidInput(
            format!(
                "unknown profile '{}' (use student, researcher, or cold)",
                name.chars().take(40).collect::<String>()
            ),
        )))
    }
}

fn reco_error(err: crate::recommendation::RecoError) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(serde_json::json!({ "error": err.to_string() })),
    )
}

/// `GET /api/feed?profile=student|researcher|cold&limit=10`
/// Ranks the built-in demo dataset with the Rust engine.
async fn feed_demo(
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<FeedResponse>, (StatusCode, Json<serde_json::Value>)> {
    let profile_name = query.get("profile").map_or("student", String::as_str);
    validate_demo_profile_name(profile_name)?;
    let profile = demo::demo_profile(profile_name);
    let now = now_ms();
    let limit = parse_limit(&query).map_err(reco_error)?;
    let engine = RecommendationEngine::default();
    let items = engine
        .rank_posts(&profile, &demo::demo_posts(now), now, limit)
        .map_err(reco_error)?;
    let metrics = evaluation::evaluate(&items);
    Ok(Json(FeedResponse {
        engine: "rust-weighted-v1",
        cold_start: profile.is_cold_start(),
        items,
        metrics,
    }))
}

#[derive(Debug, Deserialize)]
pub struct FeedRequest {
    #[serde(default)]
    pub profile: UserProfile,
    /// Candidate posts. Empty/absent means "rank the demo dataset".
    #[serde(default)]
    pub posts: Vec<Post>,
    #[serde(default)]
    pub limit: Option<usize>,
    /// Epoch ms "now" for reproducible ranking; defaults to server time.
    #[serde(default)]
    pub now_ms: Option<i64>,
}

/// `POST /api/feed` — the main app sends its candidate posts + reader
/// profile to the Rust engine and gets back a ranked, explained feed.
/// This is the service boundary: the engine never touches the database.
async fn feed_custom(
    Json(request): Json<FeedRequest>,
) -> Result<Json<FeedResponse>, (StatusCode, Json<serde_json::Value>)> {
    let now = request.now_ms.unwrap_or_else(now_ms);
    let limit = request.limit.unwrap_or(10);
    if !(1..=800).contains(&limit) {
        return Err(reco_error(crate::recommendation::RecoError::InvalidInput(
            "limit must be between 1 and 800".into(),
        )));
    }
    let posts = if request.posts.is_empty() {
        demo::demo_posts(now)
    } else {
        request.posts
    };
    let engine = RecommendationEngine::default();
    let items = engine
        .rank_posts(&request.profile, &posts, now, limit)
        .map_err(reco_error)?;
    let metrics = evaluation::evaluate(&items);
    Ok(Json(FeedResponse {
        engine: "rust-weighted-v1",
        cold_start: request.profile.is_cold_start(),
        items,
        metrics,
    }))
}

/// `GET /api/books?profile=student&limit=10` — the learning library,
/// ranked by relevance, quality, learning value, and credibility.
async fn books_demo(
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<BooksResponse>, (StatusCode, Json<serde_json::Value>)> {
    let profile_name = query.get("profile").map_or("student", String::as_str);
    validate_demo_profile_name(profile_name)?;
    let profile = demo::demo_profile(profile_name);
    let now = now_ms();
    let limit = parse_limit(&query).map_err(reco_error)?;
    let engine = RecommendationEngine::default();
    let items = engine
        .rank_books(&profile, &demo::demo_books(now), now, limit)
        .map_err(reco_error)?;
    Ok(Json(BooksResponse {
        engine: "rust-weighted-v1",
        cold_start: profile.is_cold_start(),
        items,
    }))
}

#[derive(Debug, Deserialize)]
pub struct BooksRequest {
    #[serde(default)]
    pub profile: UserProfile,
    /// Candidate books. Empty/absent means "rank the demo catalog".
    #[serde(default)]
    pub books: Vec<Book>,
    #[serde(default)]
    pub limit: Option<usize>,
    /// Epoch ms "now" for reproducible ranking; defaults to server time.
    #[serde(default)]
    pub now_ms: Option<i64>,
}

/// `POST /api/books` — rank caller-supplied books with the same engine
/// and validation as the feed.
async fn books_custom(
    Json(request): Json<BooksRequest>,
) -> Result<Json<BooksResponse>, (StatusCode, Json<serde_json::Value>)> {
    let now = request.now_ms.unwrap_or_else(now_ms);
    let limit = request.limit.unwrap_or(10);
    if !(1..=800).contains(&limit) {
        return Err(reco_error(crate::recommendation::RecoError::InvalidInput(
            "limit must be between 1 and 800".into(),
        )));
    }
    let books = if request.books.is_empty() {
        demo::demo_books(now)
    } else {
        request.books
    };
    let engine = RecommendationEngine::default();
    let items = engine
        .rank_books(&request.profile, &books, now, limit)
        .map_err(reco_error)?;
    Ok(Json(BooksResponse {
        engine: "rust-weighted-v1",
        cold_start: request.profile.is_cold_start(),
        items,
    }))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;
    use crate::database::Database;

    fn test_state() -> AppState {
        AppState {
            database: Database::from_database_url(None),
            ai_configured: false,
        }
    }

    async fn get(app: &Router, path: &str) -> axum::response::Response {
        app.clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn health_is_available_without_a_database() {
        let response = get(&router(test_state()), "/api/health").await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(value["status"], "ok");
        assert_eq!(value["database"]["status"], "not_configured");
        assert_eq!(value["ai_configured"], false);
    }

    #[tokio::test]
    async fn public_config_never_exposes_credentials() {
        let state = AppState {
            database: Database::from_database_url(None),
            ai_configured: true,
        };
        let response = get(&router(state), "/api/config").await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(value["ai_configured"], true);
        assert!(value.get("ai_api_key").is_none());
        assert!(value.get("database_url").is_none());
        assert!(value.get("ai_base_url").is_none());
    }

    #[tokio::test]
    async fn every_response_carries_the_hardening_headers() {
        let response = get(&router(test_state()), "/api/health").await;
        let headers = response.headers();

        assert_eq!(
            headers
                .get("x-content-type-options")
                .map(|v| v.to_str().unwrap()),
            Some("nosniff")
        );
        assert_eq!(
            headers.get("x-frame-options").map(|v| v.to_str().unwrap()),
            Some("DENY")
        );
        assert_eq!(
            headers.get("referrer-policy").map(|v| v.to_str().unwrap()),
            Some("no-referrer")
        );
        assert_eq!(
            headers.get("cache-control").map(|v| v.to_str().unwrap()),
            Some("no-store")
        );

        let csp = headers
            .get("content-security-policy")
            .expect("CSP header missing")
            .to_str()
            .unwrap()
            .to_owned();
        assert!(csp.contains("frame-ancestors 'none'"));
        assert!(csp.contains("default-src 'none'"));
    }

    #[tokio::test]
    async fn cross_origin_requests_are_not_enabled() {
        let response = get(&router(test_state()), "/api/health").await;
        let headers = response.headers();

        assert!(headers.get("access-control-allow-origin").is_none());
        assert!(headers.get("access-control-allow-credentials").is_none());
        assert!(headers.get("access-control-allow-headers").is_none());
    }

    #[tokio::test]
    async fn rate_limit_rejects_once_the_budget_is_spent() {
        let app = router_with_limiter(test_state(), RateLimiter::new(2, Duration::from_secs(60)));

        assert_eq!(get(&app, "/api/health").await.status(), StatusCode::OK);
        assert_eq!(get(&app, "/api/health").await.status(), StatusCode::OK);

        let rejected = get(&app, "/api/health").await;
        assert_eq!(rejected.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            rejected
                .headers()
                .get("retry-after")
                .map(|v| v.to_str().unwrap()),
            Some("30")
        );
    }

    #[tokio::test]
    async fn rate_limit_keys_are_per_client() {
        let app = router_with_limiter(test_state(), RateLimiter::new(1, Duration::from_secs(60)));

        let first = app
            .clone()
            .oneshot(
                Request::get("/api/health")
                    .header("x-real-ip", "198.51.100.7")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::OK);

        let same_client = app
            .clone()
            .oneshot(
                Request::get("/api/health")
                    .header("x-real-ip", "198.51.100.7")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(same_client.status(), StatusCode::TOO_MANY_REQUESTS);

        let other_client = app
            .clone()
            .oneshot(
                Request::get("/api/health")
                    .header("x-real-ip", "198.51.100.8")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(other_client.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn custom_books_endpoint_ranks_and_validates() {
        let book = serde_json::json!({
            "id": "custom-1",
            "title": "Custom Book",
            "author": {"id": "a1", "name": "Author One"},
            "description": "A caller-supplied book.",
            "topics": ["psychology"],
            "level": "student",
            "chapters": 10,
            "sources": [{"title": "Publisher", "url": "https://example.org/book"}],
            "quality": {
                "completeness": 0.9, "clarity": 0.9, "usefulness": 0.9,
                "learning_value": 0.9, "evidence_quality": 0.8,
                "source_transparency": 0.9, "corrections_handled": 0.8
            },
            "published_at_ms": 1_700_000_000_000_i64
        });
        let body =
            serde_json::json!({ "books": [book], "now_ms": 1_800_000_000_000_i64 }).to_string();
        let response = router(test_state())
            .oneshot(
                Request::post("/api/books")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["items"][0]["book"]["id"], "custom-1");

        // Out-of-range quality signals are rejected, not clamped silently.
        let mut bad = book.clone();
        bad["quality"]["completeness"] = serde_json::json!(7.0);
        let body = serde_json::json!({ "books": [bad] }).to_string();
        let response = router(test_state())
            .oneshot(
                Request::post("/api/books")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn unknown_demo_profile_is_rejected() {
        let response = get(&router(test_state()), "/api/feed?profile=bogus").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let response = get(&router(test_state()), "/api/books?profile=bogus").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn unknown_routes_are_not_exposed() {
        let response = get(&router(test_state()), "/api/secret").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response
                .headers()
                .get("x-content-type-options")
                .map(|v| v.to_str().unwrap()),
            Some("nosniff")
        );
    }
}
