use serde::Deserialize;

fn default_api_bind_addr() -> String {
    "127.0.0.1:8080".to_string()
}

fn default_history_limit() -> i64 {
    200
}
fn default_circuit_breaker_threshold() -> u32 {
    3
}
fn default_circuit_breaker_cooldown_sec() -> u64 {
    10
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServiceConfig {
    pub mode: String, // "mock" | "pyth"
    pub solana_rpc_url: String,
    pub redis_url: String,
    pub database_url: String,
    #[serde(default = "default_api_bind_addr")]
    pub api_bind_addr: String,
    #[serde(default = "default_history_limit")]
    pub history_default_limit: i64,
    #[serde(default = "default_circuit_breaker_threshold")]
    pub source_circuit_breaker_threshold: u32,
    #[serde(default = "default_circuit_breaker_cooldown_sec")]
    pub source_circuit_breaker_cooldown_sec: u64,
    pub update_interval_ms: u64,
    pub per_symbol_max_consecutive_failures: u32,
    pub symbols: Vec<SymbolConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SymbolConfig {
    pub symbol: String,
    pub pyth_feed: Option<String>,
    pub pyth_price_url: Option<String>,
    pub switchboard_aggregator: Option<String>,
    pub switchboard_price_url: Option<String>,
    pub max_staleness_sec: i64,
    pub max_confidence_bps: u64,
    pub max_deviation_bps: u64,
}

