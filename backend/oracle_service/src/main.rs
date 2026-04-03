mod config;
mod clients;
mod manager;
mod price;

use crate::config::{ServiceConfig, SymbolConfig};
use crate::manager::OracleManager;
use crate::price::{fixed_to_decimal_string, fixed_to_decimal_string_u64, normalize_prices_to_expo};
use aggregator::consensus::validate_price_consensus_with_confidence;
use aggregator::types::{PriceData, PriceSource};
use axum::{
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    Json, Router,
};
use chrono::{DateTime, Utc};
use deadpool_postgres::{Pool, Runtime};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::time::{sleep, Duration};
use tokio_postgres::NoTls;
use tracing::{error, info, warn};

#[derive(Debug, Error)]
enum OracleServiceError {
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("postgres error: {0}")]
    Postgres(#[from] tokio_postgres::Error),
    #[error("other error: {0}")]
    Other(String),
}

#[derive(Clone)]
struct AppState {
    redis_client: redis::Client,
    db_pool: Pool,
    symbols: Arc<Vec<String>>,
    last_good: Arc<tokio::sync::Mutex<HashMap<String, PriceData>>>,
    failure_counts: Arc<tokio::sync::Mutex<HashMap<String, u32>>>,
    started_at: i64,
    history_default_limit: i64,
    max_failures: u32,
    ws_tx: tokio::sync::broadcast::Sender<WsEvent>,
}

#[derive(Serialize)]
struct CurrentPriceResponse {
    symbol: String,
    price: String,
    confidence: Option<String>,
    timestamp: Option<String>,
    source: String,
}

#[derive(Serialize)]
struct HistoryPoint {
    symbol: String,
    price: String,
    confidence: Option<String>,
    timestamp: String,
}

#[derive(Serialize, Deserialize)]
struct SourcePriceResponse {
    source: String,
    price: String,
    confidence: String,
    timestamp: i64,
}

#[derive(Serialize)]
struct SymbolHealth {
    symbol: String,
    failures: u32,
    max_failures: u32,
    healthy: bool,
    last_update_unix: Option<i64>,
}

#[derive(Serialize)]
struct HealthResponse {
    uptime_sec: i64,
    symbols: Vec<SymbolHealth>,
}

#[derive(Deserialize)]
struct HistoryQuery {
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct AlertQuery {
    limit: Option<i64>,
}

#[derive(Serialize)]
struct ApiError {
    error: String,
}

#[derive(Serialize)]
struct DeviationAlertResponse {
    id: i64,
    symbol: String,
    alert_type: String,
    message: String,
    observed_price: Option<String>,
    reference_price: Option<String>,
    deviation_bps: Option<i64>,
    source: Option<String>,
    created_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WsEvent {
    PriceUpdate {
        symbol: String,
        price: String,
        confidence: String,
        timestamp: i64,
    },
    HealthAlert {
        symbol: String,
        failures: u32,
        max_failures: u32,
    },
    ConfidenceChange {
        symbol: String,
        old_confidence: String,
        new_confidence: String,
        timestamp: i64,
    },
    LargePriceMove {
        symbol: String,
        old_price: String,
        new_price: String,
        deviation_bps: u64,
        timestamp: i64,
    },
}

#[tokio::main]
async fn main() -> Result<(), OracleServiceError> {
    let cfg_path = std::env::var("ORACLE_CONFIG_PATH").unwrap_or_else(|_| {
        let local = Path::new("oracle_service.toml");
        if local.exists() {
            "oracle_service.toml".to_string()
        } else {
            "backend/oracle_service/oracle_service.toml".to_string()
        }
    });
    let cfg_txt = std::fs::read_to_string(&cfg_path)
        .map_err(|e| OracleServiceError::Other(format!("failed reading config {cfg_path}: {e}")))?;
    let cfg: ServiceConfig = toml::from_str(&cfg_txt)
        .map_err(|e| OracleServiceError::Other(format!("failed parsing config: {e}")))?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse().unwrap()),
        )
        .init();

    info!(mode = %cfg.mode, "oracle_service starting");

    let redis_client = redis::Client::open(cfg.redis_url.as_str())
        .map_err(|e| OracleServiceError::Other(format!("redis client open error: {e}")))?;

    let mut pg_cfg = deadpool_postgres::Config::new();
    pg_cfg.url = Some(cfg.database_url.clone());
    let db_pool = pg_cfg
        .create_pool(Some(Runtime::Tokio1), NoTls)
        .map_err(|e| OracleServiceError::Other(format!("postgres pool create error: {e}")))?;

    let manager = OracleManager::new(
        cfg.mode.clone(),
        cfg.solana_rpc_url.clone(),
        cfg.source_circuit_breaker_threshold,
        cfg.source_circuit_breaker_cooldown_sec,
    );

    let last_good: Arc<tokio::sync::Mutex<HashMap<String, PriceData>>> =
        Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    let failure_counts: Arc<tokio::sync::Mutex<HashMap<String, u32>>> =
        Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    let symbol_list: Arc<Vec<String>> = Arc::new(cfg.symbols.iter().map(|s| s.symbol.clone()).collect());
    let (ws_tx, _ws_rx) = tokio::sync::broadcast::channel::<WsEvent>(1024);

    let app_state = AppState {
        redis_client: redis_client.clone(),
        db_pool: db_pool.clone(),
        symbols: symbol_list,
        last_good: last_good.clone(),
        failure_counts: failure_counts.clone(),
        started_at: unix_now_secs(),
        history_default_limit: cfg.history_default_limit,
        max_failures: cfg.per_symbol_max_consecutive_failures,
        ws_tx: ws_tx.clone(),
    };

    let mode = cfg.mode.clone();
    for symbol_cfg in cfg.symbols.clone() {
        let redis_client = redis_client.clone();
        let db_pool = db_pool.clone();
        let manager = manager.clone();
        let last_good = last_good.clone();
        let failure_counts = failure_counts.clone();
        let update_interval_ms = cfg.update_interval_ms;
        let max_failures = cfg.per_symbol_max_consecutive_failures;
        let ws_tx = ws_tx.clone();
        let mode = mode.clone();
        tokio::spawn(async move {
            let _ = run_symbol_loop(
                symbol_cfg,
                manager,
                redis_client,
                db_pool,
                last_good,
                failure_counts,
                mode,
                update_interval_ms,
                max_failures,
                ws_tx,
            )
            .await;
        });
    }

    let app = Router::new()
        .route("/oracle/price/:symbol", get(get_oracle_price))
        .route("/oracle/prices", get(get_oracle_prices))
        .route("/oracle/history/:symbol", get(get_oracle_history))
        .route("/oracle/sources/:symbol", get(get_oracle_sources))
        .route("/oracle/health", get(get_oracle_health))
        .route("/oracle/alerts", get(get_oracle_alerts))
        .route("/oracle/ws", get(ws_oracle_stream))
        .route("/internal/funding/mark/:symbol", get(get_internal_mark_price))
        .route("/internal/liquidation/mark/:symbol", get(get_internal_mark_price))
        .route("/internal/position/mark/:symbol", get(get_internal_mark_price))
        .route("/internal/settlement/mark/:symbol", get(get_internal_mark_price))
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind(&cfg.api_bind_addr)
        .await
        .map_err(|e| OracleServiceError::Other(format!("failed binding {}: {e}", cfg.api_bind_addr)))?;
    info!(addr = %cfg.api_bind_addr, "http api listening");
    axum::serve(listener, app)
        .await
        .map_err(|e| OracleServiceError::Other(format!("http server error: {e}")))
}

async fn run_symbol_loop(
    symbol_cfg: SymbolConfig,
    manager: OracleManager,
    redis_client: redis::Client,
    db_pool: Pool,
    last_good: Arc<tokio::sync::Mutex<HashMap<String, PriceData>>>,
    failure_counts: Arc<tokio::sync::Mutex<HashMap<String, u32>>>,
    mode: String,
    update_interval_ms: u64,
    per_symbol_max_consecutive_failures: u32,
    ws_tx: tokio::sync::broadcast::Sender<WsEvent>,
) -> Result<(), OracleServiceError> {
    let mut consecutive_failures: u32 = 0;
    let mut redis_conn: Option<redis::aio::MultiplexedConnection> = None;

    let mut mock_price_decimal: f64 = match symbol_cfg.symbol.as_str() {
        "BTCUSD" => 65000.0,
        "ETHUSD" => 3500.0,
        _ => 100.0,
    };

    loop {
        let interval_start = SystemTime::now();
        let result = fetch_consensus_for_symbol(&symbol_cfg, &manager, &mode, &mut mock_price_decimal).await;

        match result {
            Ok(Some(consensus)) => {
                consecutive_failures = 0;
                {
                    let mut fc = failure_counts.lock().await;
                    fc.insert(symbol_cfg.symbol.clone(), 0);
                }
                let price_decimal = consensus.price_decimal.clone();
                let confidence_decimal = consensus.confidence_decimal.clone();
                let timestamp = consensus.timestamp;

                if redis_conn.is_none() {
                    match redis_client.get_multiplexed_tokio_connection().await {
                        Ok(c) => redis_conn = Some(c),
                        Err(e) => {
                            warn!(symbol = %symbol_cfg.symbol, error = %e, "redis unavailable; skipping redis write");
                        }
                    }
                }

                if let Some(conn) = redis_conn.as_mut() {
                    if let Err(e) = conn.set::<_, _, ()>(&symbol_cfg.symbol, &price_decimal).await {
                        warn!(symbol = %symbol_cfg.symbol, error = %e, "redis set failed; continuing");
                    }
                    let sources_key = format!("sources:{}", symbol_cfg.symbol);
                    let sources_json =
                        serde_json::to_string(&consensus.source_prices).unwrap_or_else(|_| "[]".to_string());
                    if let Err(e) = conn.set::<_, _, ()>(sources_key, sources_json).await {
                        warn!(symbol = %symbol_cfg.symbol, error = %e, "redis sources set failed");
                    }
                }

                match db_pool.get().await {
                    Ok(client) => {
                        if let Err(e) = client
                            .execute(
                                "INSERT INTO prices (symbol, price, confidence, source, timestamp) VALUES ($1::text, $2::text::numeric, $3::text::numeric, $4::text, to_timestamp($5::bigint))",
                                &[
                                    &symbol_cfg.symbol,
                                    &price_decimal,
                                    &confidence_decimal,
                                    &price_source_to_string(&consensus.source),
                                    &timestamp,
                                ],
                            )
                            .await
                        {
                            warn!(symbol = %symbol_cfg.symbol, error = %e, "postgres insert failed; continuing");
                        }
                    }
                    Err(e) => {
                        warn!(symbol = %symbol_cfg.symbol, error = %e, "postgres pool unavailable; skipping insert");
                    }
                }

                {
                    let mut lg = last_good.lock().await;
                    let prev = lg.get(&symbol_cfg.symbol).cloned();
                    let next = PriceData {
                        price: consensus.price_fixed,
                        confidence: consensus.confidence_fixed,
                        expo: consensus.expo,
                        timestamp: consensus.timestamp,
                        source: consensus.source,
                    };
                    if let Some(prev_price) = prev {
                        if let Some(move_bps) = deviation_bps(prev_price.price, next.price) {
                            if move_bps > symbol_cfg.max_deviation_bps {
                                let _ = ws_tx.send(WsEvent::LargePriceMove {
                                    symbol: symbol_cfg.symbol.clone(),
                                    old_price: fixed_to_decimal_string(prev_price.price as i128, next.expo),
                                    new_price: fixed_to_decimal_string(next.price as i128, next.expo),
                                    deviation_bps: move_bps,
                                    timestamp: next.timestamp,
                                });
                                if let Ok(client) = db_pool.get().await {
                                    let _ = client
                                        .execute(
                                            "INSERT INTO deviation_alerts (symbol, alert_type, message, observed_price, reference_price, deviation_bps, source) VALUES ($1, $2, $3, $4::text::numeric, $5::text::numeric, $6, $7)",
                                            &[
                                                &symbol_cfg.symbol,
                                                &"large_price_move",
                                                &format!("symbol exceeded deviation threshold: {} bps", move_bps),
                                                &fixed_to_decimal_string(next.price as i128, next.expo),
                                                &fixed_to_decimal_string(prev_price.price as i128, next.expo),
                                                &(move_bps as i64),
                                                &price_source_to_string(&next.source),
                                            ],
                                        )
                                        .await;
                                }
                            }
                        }
                        if let Some(conf_bps_move) =
                            deviation_bps(prev_price.confidence as i64, next.confidence as i64)
                        {
                            if conf_bps_move >= 100 {
                                let _ = ws_tx.send(WsEvent::ConfidenceChange {
                                    symbol: symbol_cfg.symbol.clone(),
                                    old_confidence: fixed_to_decimal_string_u64(prev_price.confidence, next.expo),
                                    new_confidence: fixed_to_decimal_string_u64(next.confidence, next.expo),
                                    timestamp: next.timestamp,
                                });
                            }
                        }
                    }
                    lg.insert(symbol_cfg.symbol.clone(), next);
                }

                info!(symbol = %symbol_cfg.symbol, price = %price_decimal, confidence = %confidence_decimal, ts = timestamp, "oracle update");
                let _ = ws_tx.send(WsEvent::PriceUpdate {
                    symbol: symbol_cfg.symbol.clone(),
                    price: price_decimal,
                    confidence: confidence_decimal,
                    timestamp,
                });
                if let Ok(client) = db_pool.get().await {
                    let _ = client
                        .execute(
                            "INSERT INTO oracle_health_metrics (symbol, source, is_healthy, consecutive_failures, confidence_bps) VALUES ($1, $2, $3, $4, $5)",
                            &[
                                &symbol_cfg.symbol,
                                &"consensus",
                                &true,
                                &(0_i32),
                                &(crate::price::confidence_bps(consensus.price_fixed, consensus.confidence_fixed)
                                    .unwrap_or(0) as i64),
                            ],
                        )
                        .await;
                }
            }
            Ok(None) => {
                consecutive_failures = consecutive_failures.saturating_add(1);
                {
                    let mut fc = failure_counts.lock().await;
                    fc.insert(symbol_cfg.symbol.clone(), consecutive_failures);
                }
                if consecutive_failures > per_symbol_max_consecutive_failures {
                    error!(
                        symbol = %symbol_cfg.symbol,
                        failures = consecutive_failures,
                        threshold = per_symbol_max_consecutive_failures,
                        "symbol exceeded max consecutive failures"
                    );
                    let _ = ws_tx.send(WsEvent::HealthAlert {
                        symbol: symbol_cfg.symbol.clone(),
                        failures: consecutive_failures,
                        max_failures: per_symbol_max_consecutive_failures,
                    });
                }
                warn!(symbol = %symbol_cfg.symbol, failures = consecutive_failures, "no valid consensus this round");
                if let Ok(client) = db_pool.get().await {
                    let _ = client
                        .execute(
                            "INSERT INTO oracle_health_metrics (symbol, source, is_healthy, consecutive_failures) VALUES ($1, $2, $3, $4)",
                            &[&symbol_cfg.symbol, &"consensus", &false, &(consecutive_failures as i32)],
                        )
                        .await;
                }
            }
            Err(e) => {
                consecutive_failures = consecutive_failures.saturating_add(1);
                {
                    let mut fc = failure_counts.lock().await;
                    fc.insert(symbol_cfg.symbol.clone(), consecutive_failures);
                }
                error!(symbol = %symbol_cfg.symbol, error = %e, failures = consecutive_failures, "failed consensus fetch");
                if let Ok(client) = db_pool.get().await {
                    let _ = client
                        .execute(
                            "INSERT INTO oracle_health_metrics (symbol, source, is_healthy, consecutive_failures) VALUES ($1, $2, $3, $4)",
                            &[&symbol_cfg.symbol, &"consensus", &false, &(consecutive_failures as i32)],
                        )
                        .await;
                }
            }
        }

        let elapsed = interval_start.elapsed().unwrap_or_default();
        let interval_ms = update_interval_ms;
        if elapsed < Duration::from_millis(interval_ms) {
            sleep(Duration::from_millis(interval_ms) - elapsed).await;
        }
    }
}

struct ConsensusOutput {
    price_fixed: i64,
    confidence_fixed: u64,
    expo: i32,
    source: PriceSource,
    price_decimal: String,
    confidence_decimal: String,
    timestamp: i64,
    source_prices: Vec<SourcePriceResponse>,
}

async fn fetch_consensus_for_symbol(
    symbol_cfg: &SymbolConfig,
    manager: &OracleManager,
    mode: &str,
    mock_price_decimal: &mut f64,
) -> Result<Option<ConsensusOutput>, OracleServiceError> {
    let sources = manager
        .fetch_sources(symbol_cfg, mock_price_decimal)
        .await
        .map_err(OracleServiceError::Other)?;
    if sources.is_empty() {
        if mode == "pyth" {
            return Err(OracleServiceError::Other("no pyth/switchboard sources".to_string()));
        }
        return Ok(None);
    }

    let target_expo = sources[0].expo;
    let sources = normalize_prices_to_expo(sources, target_expo);
    let res = validate_price_consensus_with_confidence(&sources, symbol_cfg.max_deviation_bps)
        .map_err(|e| OracleServiceError::Other(format!("consensus error: {e}")))?;

    let confidence_fixed = res.confidence;
    let price_fixed = res.price;
    let price_decimal = fixed_to_decimal_string(price_fixed as i128, target_expo);
    let confidence_decimal = fixed_to_decimal_string_u64(confidence_fixed, target_expo);
    let timestamp = sources.iter().map(|s| s.timestamp).max().unwrap_or(unix_now_secs());

    let source_prices = sources
        .iter()
        .map(|s| SourcePriceResponse {
            source: price_source_to_string(&s.source),
            price: fixed_to_decimal_string(s.price as i128, s.expo),
            confidence: fixed_to_decimal_string_u64(s.confidence, s.expo),
            timestamp: s.timestamp,
        })
        .collect::<Vec<_>>();

    let consensus_source = if sources.iter().any(|s| s.source == PriceSource::Pyth) {
        PriceSource::Pyth
    } else {
        PriceSource::Internal
    };

    Ok(Some(ConsensusOutput {
        price_fixed,
        confidence_fixed,
        expo: target_expo,
        source: consensus_source,
        price_decimal,
        confidence_decimal,
        timestamp,
        source_prices,
    }))
}

fn unix_now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn deviation_bps(old_value: i64, new_value: i64) -> Option<u64> {
    let denom = (old_value as i128).abs() as u128;
    if denom == 0 {
        return None;
    }
    let diff = (new_value as i128 - old_value as i128).unsigned_abs();
    Some((diff.saturating_mul(10_000) / denom) as u64)
}

fn price_source_to_string(source: &PriceSource) -> String {
    match source {
        PriceSource::Pyth => "pyth".to_string(),
        PriceSource::Switchboard => "switchboard".to_string(),
        PriceSource::Internal => "internal".to_string(),
    }
}

async fn get_oracle_price(
    State(state): State<AppState>,
    AxumPath(symbol): AxumPath<String>,
) -> impl IntoResponse {
    let mut redis_conn = match state.redis_client.get_multiplexed_tokio_connection().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("redis unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    let redis_price: Option<String> = redis_conn.get(&symbol).await.ok();
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("db unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    let row = client
        .query_opt(
            "SELECT price::text, confidence::text, timestamp FROM prices WHERE symbol = $1 ORDER BY timestamp DESC LIMIT 1",
            &[&symbol],
        )
        .await;
    match row {
        Ok(Some(r)) => {
            let price_db: String = r.get(0);
            let confidence: Option<String> = r.get(1);
            let ts: std::time::SystemTime = r.get(2);
            (
                StatusCode::OK,
                Json(CurrentPriceResponse {
                    symbol,
                    price: redis_price.unwrap_or(price_db),
                    confidence,
                    timestamp: Some(DateTime::<Utc>::from(ts).to_rfc3339()),
                    source: "consensus".to_string(),
                }),
            )
                .into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                error: "symbol not found".to_string(),
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                error: format!("query error: {e}"),
            }),
        )
            .into_response(),
    }
}

async fn get_oracle_prices(State(state): State<AppState>) -> impl IntoResponse {
    let mut redis_conn = match state.redis_client.get_multiplexed_tokio_connection().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("redis unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    let mut out = Vec::<CurrentPriceResponse>::new();
    for symbol in state.symbols.iter() {
        if let Ok(Some(price)) = redis_conn.get::<_, Option<String>>(symbol).await {
            out.push(CurrentPriceResponse {
                symbol: symbol.clone(),
                price,
                confidence: None,
                timestamp: None,
                source: "consensus".to_string(),
            });
        }
    }
    (StatusCode::OK, Json(out)).into_response()
}

async fn get_oracle_history(
    State(state): State<AppState>,
    AxumPath(symbol): AxumPath<String>,
    Query(query): Query<HistoryQuery>,
) -> impl IntoResponse {
    let limit = query
        .limit
        .unwrap_or(state.history_default_limit)
        .clamp(1, 5000);
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("db unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    match client
        .query(
            "SELECT symbol, price::text, confidence::text, timestamp FROM prices WHERE symbol = $1 ORDER BY timestamp DESC LIMIT $2",
            &[&symbol, &limit],
        )
        .await
    {
        Ok(rows) => {
            let points = rows
                .into_iter()
                .map(|r| {
                    let ts: std::time::SystemTime = r.get(3);
                    HistoryPoint {
                        symbol: r.get(0),
                        price: r.get(1),
                        confidence: r.get(2),
                        timestamp: DateTime::<Utc>::from(ts).to_rfc3339(),
                    }
                })
                .collect::<Vec<_>>();
            (StatusCode::OK, Json(points)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                error: format!("query error: {e}"),
            }),
        )
            .into_response(),
    }
}

async fn get_oracle_sources(
    State(state): State<AppState>,
    AxumPath(symbol): AxumPath<String>,
) -> impl IntoResponse {
    let mut redis_conn = match state.redis_client.get_multiplexed_tokio_connection().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("redis unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    let key = format!("sources:{symbol}");
    let sources_json: Option<String> = redis_conn.get(key).await.ok();
    match sources_json {
        Some(v) => match serde_json::from_str::<Vec<SourcePriceResponse>>(&v) {
            Ok(parsed) => (StatusCode::OK, Json(parsed)).into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiError {
                    error: format!("source parse error: {e}"),
                }),
            )
                .into_response(),
        },
        None => (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                error: "no source prices for symbol".to_string(),
            }),
        )
            .into_response(),
    }
}

async fn get_oracle_health(State(state): State<AppState>) -> impl IntoResponse {
    let now = unix_now_secs();
    let failures = state.failure_counts.lock().await.clone();
    let last_good = state.last_good.lock().await.clone();
    let mut symbols = Vec::new();
    for sym in state.symbols.iter() {
        let failure_count = *failures.get(sym).unwrap_or(&0);
        let last_update = last_good.get(sym).map(|p| p.timestamp);
        symbols.push(SymbolHealth {
            symbol: sym.clone(),
            failures: failure_count,
            max_failures: state.max_failures,
            healthy: failure_count <= state.max_failures && last_update.is_some(),
            last_update_unix: last_update,
        });
    }
    (
        StatusCode::OK,
        Json(HealthResponse {
            uptime_sec: now.saturating_sub(state.started_at),
            symbols,
        }),
    )
        .into_response()
}

async fn get_oracle_alerts(
    State(state): State<AppState>,
    Query(query): Query<AlertQuery>,
) -> impl IntoResponse {
    let limit = query.limit.unwrap_or(20).clamp(1, 500);
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiError {
                    error: format!("db unavailable: {e}"),
                }),
            )
                .into_response();
        }
    };
    match client
        .query(
            "SELECT id, symbol, alert_type, message, observed_price::text, reference_price::text, deviation_bps, source, created_at FROM deviation_alerts ORDER BY created_at DESC LIMIT $1",
            &[&limit],
        )
        .await
    {
        Ok(rows) => {
            let out = rows
                .into_iter()
                .map(|r| {
                    let ts: std::time::SystemTime = r.get(8);
                    DeviationAlertResponse {
                        id: r.get(0),
                        symbol: r.get(1),
                        alert_type: r.get(2),
                        message: r.get(3),
                        observed_price: r.get(4),
                        reference_price: r.get(5),
                        deviation_bps: r.get(6),
                        source: r.get(7),
                        created_at: DateTime::<Utc>::from(ts).to_rfc3339(),
                    }
                })
                .collect::<Vec<_>>();
            (StatusCode::OK, Json(out)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                error: format!("query error: {e}"),
            }),
        )
            .into_response(),
    }
}

async fn ws_oracle_stream(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state.ws_tx.subscribe()))
}

async fn get_internal_mark_price(
    State(state): State<AppState>,
    AxumPath(symbol): AxumPath<String>,
) -> impl IntoResponse {
    let data = state.last_good.lock().await;
    match data.get(&symbol) {
        Some(p) => (
            StatusCode::OK,
            Json(CurrentPriceResponse {
                symbol,
                price: fixed_to_decimal_string(p.price as i128, p.expo),
                confidence: Some(fixed_to_decimal_string_u64(p.confidence, p.expo)),
                timestamp: Some(DateTime::<Utc>::from(
                    std::time::UNIX_EPOCH + std::time::Duration::from_secs(p.timestamp as u64),
                )
                .to_rfc3339()),
                source: "consensus".to_string(),
            }),
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                error: "symbol not found".to_string(),
            }),
        )
            .into_response(),
    }
}

async fn handle_ws(mut socket: WebSocket, mut rx: tokio::sync::broadcast::Receiver<WsEvent>) {
    loop {
        match rx.recv().await {
            Ok(event) => {
                if let Ok(payload) = serde_json::to_string(&event) {
                    if socket.send(Message::Text(payload)).await.is_err() {
                        break;
                    }
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        }
    }
}

