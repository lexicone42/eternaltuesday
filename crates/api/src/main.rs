//! The Afterdark live-table API.
//!
//!   GET   /api/state              — all characters (any signed-in player: the
//!                                    party sees the party; nothing in a sheet
//!                                    or its log is DM-only, and it must stay so)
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
use aws_sdk_dynamodb::error::SdkError;
use aws_sdk_dynamodb::operation::put_item::PutItemError;
use aws_sdk_dynamodb::types::AttributeValue;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sheet_model::{Action, SheetState, apply};
use std::collections::HashMap;
use std::sync::Arc;

/// Every body this API accepts is one Action; the largest legitimate one is
/// a GM's SetCounters list. Anything bigger is a mistake or a hostile client.
const BODY_LIMIT: usize = 64 * 1024;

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
        .route("/api/darkness", get(get_darkness).patch(patch_darkness))
        .route("/api/treasury", get(get_treasury).patch(patch_treasury))
        .route("/api/health", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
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

type Item = HashMap<String, AttributeValue>;

/// A stored item -> (state, version). Every row in the table is the same
/// shape — a JSON `state` string beside a numeric `version` — whether it
/// holds a character, the Darkness Clock, or the treasury.
fn parse_versioned<T: DeserializeOwned>(item: &Item) -> Option<(T, u64)> {
    let json = item.get("state")?.as_s().ok()?;
    let state: T = serde_json::from_str(json).ok()?;
    let version = item.get("version").and_then(|v| v.as_n().ok()).and_then(|n| n.parse().ok()).unwrap_or(0);
    Some((state, version))
}

/// Did a conditional put lose the version race? Typed, not a Debug-string
/// search: the SDK's rendering of its errors is not a contract.
fn lost_race(e: &SdkError<PutItemError>) -> bool {
    e.as_service_error().is_some_and(|s| s.is_conditional_check_failed_exception())
}

/// One entry in a character's recent-action log (the /dm activity feed).
#[derive(Serialize, Deserialize, Clone)]
struct LogEntry {
    who: String,
    gm: bool,
    /// Epoch seconds, server clock.
    at: u64,
    action: Action,
}

const LOG_KEEP: usize = 10;

/// Decode the log entry by entry: one row written by an older or newer
/// binary must not blank the whole feed. A bad entry is dropped with a warn
/// and the rest render.
fn parse_log(item: &Item) -> Vec<LogEntry> {
    let Some(raw) = item.get("log").and_then(|v| v.as_s().ok()) else { return Vec::new() };
    let entries: Vec<serde_json::Value> = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(error = %e, "log column is not a JSON array; dropping it");
            return Vec::new();
        }
    };
    entries
        .into_iter()
        .filter_map(|v| match serde_json::from_value::<LogEntry>(v) {
            Ok(e) => Some(e),
            Err(e) => {
                tracing::warn!(error = %e, "undecodable log entry dropped");
                None
            }
        })
        .collect()
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------- routes ----------

#[derive(Serialize)]
struct StateResponse {
    state: SheetState,
    version: u64,
}

#[derive(Serialize)]
struct BoardEntry {
    state: SheetState,
    log: Vec<LogEntry>,
}

async fn get_all(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Json<Vec<BoardEntry>>> {
    // Read is party-wide (the Table Screen shows everyone's HP at a physical
    // table anyway); WRITES keep the ownership rules. Board actions stay gm.
    authenticate(&app, &headers).await?;
    let out = app.db.scan().table_name(&app.table).send().await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
    let mut entries: Vec<BoardEntry> = out.items().iter()
        .filter_map(|i| parse_versioned(i).map(|(s, _)| BoardEntry { state: s, log: parse_log(i) }))
        .collect();
    entries.sort_by(|a, b| a.state.name.cmp(&b.state.name));
    Ok(Json(entries))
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
    let (state, version) = out.item().and_then(parse_versioned)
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
    if let Some(why) = auth::gm_only_reason(&body.action).filter(|_| !claims.is_gm()) {
        return Err(err(StatusCode::FORBIDDEN, why));
    }
    // Announcements carry free text into the log; clip it at the door.
    let action = body.action.clipped();

    // Read-modify-write with optimistic version locking; retry a lost race.
    // The read is strongly consistent: an eventually-consistent read after
    // a lost race could hand back the very version that just lost.
    for _ in 0..4 {
        let out = app.db.get_item().table_name(&app.table).consistent_read(true)
            .key("slug", AttributeValue::S(slug.clone())).send().await
            .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
        let (state, version) = out.item().and_then(parse_versioned)
            .ok_or_else(|| err(StatusCode::NOT_FOUND, "character not seeded"))?;
        let mut log = out.item().map(parse_log).unwrap_or_default();
        log.push(LogEntry { who: claims.who(), gm: claims.is_gm(), at: now_epoch(), action: action.clone() });
        if log.len() > LOG_KEEP {
            let cut = log.len() - LOG_KEEP;
            log.drain(..cut);
        }
        let log_json = serde_json::to_string(&log).expect("serialize log");

        let next = apply(state, action.clone());
        let next_json = serde_json::to_string(&next).expect("serialize state");
        let put = app.db.put_item().table_name(&app.table)
            .item("slug", AttributeValue::S(slug.clone()))
            .item("state", AttributeValue::S(next_json))
            .item("version", AttributeValue::N((version + 1).to_string()))
            .item("log", AttributeValue::S(log_json))
            .item("updated_by", AttributeValue::S(claims.identity()))
            .condition_expression("attribute_not_exists(version) OR version = :v")
            .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
            .send().await;

        match put {
            Ok(_) => {
                tracing::info!(slug = %slug, by = %claims.identity(), "state patched");
                return Ok(Json(StateResponse { state: next, version: version + 1 }));
            }
            Err(e) if lost_race(&e) => continue, // someone else wrote; re-read and retry
            Err(e) => return Err(err(StatusCode::BAD_GATEWAY, format!("db: {e}"))),
        }
    }
    Err(err(StatusCode::CONFLICT, "write contention — try again"))
}

// ---------- the Darkness Clock (a party-wide singleton) ----------
//
// Same table, item key "darkness". Read: any authenticated party member (the
// whole point is that everyone watches the light burn down). Write: GM only.
// Missing item = the party's starting reserves — no seeding step needed.

const DARKNESS_KEY: &str = "darkness";

#[derive(Serialize)]
struct DarknessResponse {
    state: darkness_model::LightState,
    version: u64,
}

async fn read_darkness(app: &App) -> ApiResult<(darkness_model::LightState, u64)> {
    let out = app.db.get_item().table_name(&app.table).consistent_read(true)
        .key("slug", AttributeValue::S(DARKNESS_KEY.into())).send().await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
    Ok(out.item().and_then(parse_versioned)
        .unwrap_or_else(|| (darkness_model::LightState::party(), 0)))
}

async fn get_darkness(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Json<DarknessResponse>> {
    authenticate(&app, &headers).await?; // any party member may watch the light
    let (state, version) = read_darkness(&app).await?;
    Ok(Json(DarknessResponse { state, version }))
}

#[derive(Deserialize)]
struct DarknessPatchBody {
    action: darkness_model::Action,
}

async fn patch_darkness(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(body): Json<DarknessPatchBody>,
) -> ApiResult<Json<DarknessResponse>> {
    let claims = authenticate(&app, &headers).await?;
    if !claims.is_gm() {
        return Err(err(StatusCode::FORBIDDEN, "only the DM commands the dark"));
    }

    for _ in 0..4 {
        let (state, version) = read_darkness(&app).await?;
        let next = darkness_model::apply(state, body.action.clone());
        let next_json = serde_json::to_string(&next).expect("serialize darkness");
        let mut put = app.db.put_item().table_name(&app.table)
            .item("slug", AttributeValue::S(DARKNESS_KEY.into()))
            .item("state", AttributeValue::S(next_json))
            .item("version", AttributeValue::N((version + 1).to_string()))
            .item("updated_by", AttributeValue::S(claims.identity()));
        // version 0 = no item yet; the first-ever tick creates it.
        put = if version == 0 {
            put.condition_expression("attribute_not_exists(version)")
        } else {
            put.condition_expression("version = :v")
                .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
        };
        match put.send().await {
            Ok(_) => {
                tracing::info!(by = %claims.identity(), "darkness patched");
                return Ok(Json(DarknessResponse { state: next, version: version + 1 }));
            }
            Err(e) if lost_race(&e) => continue,
            Err(e) => return Err(err(StatusCode::BAD_GATEWAY, format!("db: {e}"))),
        }
    }
    Err(err(StatusCode::CONFLICT, "write contention — try again"))
}

// ---------- the party treasury (a party-wide singleton, like darkness) ----------
//
// Personal loot lives on each player's D&D Beyond sheet; this is the SHARED
// stash. Read AND write are party-wide: any authenticated member may add or
// spend (it is the party's gold), version-locked like everything else.

const TREASURY_KEY: &str = "treasury";

#[derive(Serialize)]
struct TreasuryResponse {
    state: sheet_model::treasury::Treasury,
    version: u64,
}

async fn read_treasury(app: &App) -> ApiResult<(sheet_model::treasury::Treasury, u64)> {
    let out = app.db.get_item().table_name(&app.table).consistent_read(true)
        .key("slug", AttributeValue::S(TREASURY_KEY.into())).send().await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, format!("db: {e}")))?;
    Ok(out.item().and_then(parse_versioned).unwrap_or_default())
}

async fn get_treasury(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Json<TreasuryResponse>> {
    authenticate(&app, &headers).await?;
    let (state, version) = read_treasury(&app).await?;
    Ok(Json(TreasuryResponse { state, version }))
}

#[derive(Deserialize)]
struct TreasuryPatchBody {
    action: sheet_model::treasury::Action,
}

async fn patch_treasury(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(body): Json<TreasuryPatchBody>,
) -> ApiResult<Json<TreasuryResponse>> {
    let claims = authenticate(&app, &headers).await?;
    for _ in 0..4 {
        let (state, version) = read_treasury(&app).await?;
        let next = sheet_model::treasury::apply(state, body.action.clone());
        let next_json = serde_json::to_string(&next).expect("serialize treasury");
        let mut put = app.db.put_item().table_name(&app.table)
            .item("slug", AttributeValue::S(TREASURY_KEY.into()))
            .item("state", AttributeValue::S(next_json))
            .item("version", AttributeValue::N((version + 1).to_string()))
            .item("updated_by", AttributeValue::S(claims.identity()));
        put = if version == 0 {
            put.condition_expression("attribute_not_exists(version)")
        } else {
            put.condition_expression("version = :v")
                .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
        };
        match put.send().await {
            Ok(_) => {
                tracing::info!(by = %claims.identity(), "treasury patched");
                return Ok(Json(TreasuryResponse { state: next, version: version + 1 }));
            }
            Err(e) if lost_race(&e) => continue,
            Err(e) => return Err(err(StatusCode::BAD_GATEWAY, format!("db: {e}"))),
        }
    }
    Err(err(StatusCode::CONFLICT, "write contention \u{2014} try again"))
}
