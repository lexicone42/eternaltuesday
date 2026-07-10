//! The Afterdark live-table API.
//!
//!   GET   /api/state              — all characters (GM only) — the DM board
//!   GET   /api/state/{slug}       — one character (GM or owner)
//!   PATCH /api/state/{slug}       — apply an Action (GM or owner)
//!
//! Authentication: Cognito id_token as a Bearer (see auth.rs). Authorization:
//! by character ownership — a player touches only their own slug; the GM
//! touches anyone. The authoritative `sheet_model::apply` runs here before
//! persist, so a client's optimistic update can never desync the truth.
//!
//! Persistence: DynamoDB, read-modify-write with optimistic version locking so
//! a player and the DM poking the same sheet can't clobber each other.

mod auth;

use auth::{AuthError, Verifier};
use aws_sdk_dynamodb::types::AttributeValue;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use serde::{Deserialize, Serialize};
use sheet_model::{Action, SheetState, apply};
use std::sync::Arc;

struct App {
    db: aws_sdk_dynamodb::Client,
    table: String,
    verifier: Verifier,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .without_time()
        .init();

    let config = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
    let table = std::env::var("DYNAMODB_TABLE").expect("DYNAMODB_TABLE");
    let pool_id = std::env::var("COGNITO_USER_POOL_ID").expect("COGNITO_USER_POOL_ID");
    let client_id = std::env::var("COGNITO_CLIENT_ID").expect("COGNITO_CLIENT_ID");

    let app = Arc::new(App {
        db: aws_sdk_dynamodb::Client::new(&config),
        table,
        verifier: Verifier::new(&pool_id, &client_id).await.expect("JWKS init"),
    });

    let router = Router::new()
        .route("/api/state", get(get_all))
        .route("/api/state/{slug}", get(get_one).patch(patch_one))
        .route("/api/health", get(|| async { "ok" }))
        .with_state(app);

    tracing::info!("live-table API starting");
    lambda_http::run(router).await.expect("lambda runtime");
}

// ---------- helpers ----------

#[derive(Serialize)]
struct ApiError {
    error: String,
}

fn err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ApiError>) {
    (status, Json(ApiError { error: msg.into() }))
}

type ApiResult<T> = Result<T, (StatusCode, Json<ApiError>)>;

async fn authenticate(app: &App, headers: &HeaderMap) -> ApiResult<auth::Claims> {
    let bearer = headers.get("authorization").and_then(|v| v.to_str().ok());
    match app.verifier.verify(bearer).await {
        Ok(c) => Ok(c),
        Err(AuthError::Missing) => Err(err(StatusCode::UNAUTHORIZED, "missing bearer token")),
        Err(AuthError::Invalid(m)) => Err(err(StatusCode::UNAUTHORIZED, format!("invalid token: {m}"))),
    }
}

/// A stored item -> (SheetState, version).
fn parse_item(item: &std::collections::HashMap<String, AttributeValue>) -> Option<(SheetState, u64)> {
    let json = item.get("state")?.as_s().ok()?;
    let state: SheetState = serde_json::from_str(json).ok()?;
    let version = item.get("version").and_then(|v| v.as_n().ok()).and_then(|n| n.parse().ok()).unwrap_or(0);
    Some((state, version))
}

// ---------- routes ----------

#[derive(Serialize)]
struct StateResponse {
    state: SheetState,
    version: u64,
}

async fn get_all(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Json<Vec<SheetState>>> {
    let claims = authenticate(&app, &headers).await?;
    if !claims.is_gm() {
        return Err(err(StatusCode::FORBIDDEN, "the board is the DM's chair"));
    }
    let out = app.db.scan().table_name(&app.table).send().await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
    let mut states: Vec<SheetState> = out.items().iter().filter_map(|i| parse_item(i).map(|(s, _)| s)).collect();
    states.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Json(states))
}

async fn get_one(
    State(app): State<Arc<App>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<StateResponse>> {
    let claims = authenticate(&app, &headers).await?;
    if !claims.may_touch(&slug) {
        return Err(err(StatusCode::FORBIDDEN, "not your character"));
    }
    let out = app.db.get_item().table_name(&app.table)
        .key("slug", AttributeValue::S(slug.clone())).send().await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
    let (state, version) = out.item().and_then(parse_item)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "character not seeded"))?;
    Ok(Json(StateResponse { state, version }))
}

#[derive(Deserialize)]
struct PatchBody {
    action: Action,
}

async fn patch_one(
    State(app): State<Arc<App>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(body): Json<PatchBody>,
) -> ApiResult<Json<StateResponse>> {
    let claims = authenticate(&app, &headers).await?;
    if !claims.may_touch(&slug) {
        return Err(err(StatusCode::FORBIDDEN, "not your character"));
    }

    // Read-modify-write with optimistic version locking; retry a lost race.
    for _ in 0..4 {
        let out = app.db.get_item().table_name(&app.table)
            .key("slug", AttributeValue::S(slug.clone())).send().await
            .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
        let (state, version) = out.item().and_then(parse_item)
            .ok_or_else(|| err(StatusCode::NOT_FOUND, "character not seeded"))?;

        let next = apply(state, body.action.clone());
        let next_json = serde_json::to_string(&next).expect("serialize state");
        let put = app.db.put_item().table_name(&app.table)
            .item("slug", AttributeValue::S(slug.clone()))
            .item("state", AttributeValue::S(next_json))
            .item("version", AttributeValue::N((version + 1).to_string()))
            .item("updated_by", AttributeValue::S(claims.who()))
            .condition_expression("attribute_not_exists(version) OR version = :v")
            .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
            .send().await;

        match put {
            Ok(_) => {
                tracing::info!(slug = %slug, by = %claims.who(), "state patched");
                return Ok(Json(StateResponse { state: next, version: version + 1 }));
            }
            Err(e) => {
                let msg = format!("{e:?}");
                if msg.contains("ConditionalCheckFailed") {
                    continue; // someone else wrote; re-read and retry
                }
                return Err(err(StatusCode::BAD_GATEWAY, format!("db: {e}")));
            }
        }
    }
    Err(err(StatusCode::CONFLICT, "write contention — try again"))
}
