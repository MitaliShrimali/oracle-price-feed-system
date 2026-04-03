use crate::clients::{pyth::PythClient, switchboard::SwitchboardClient};
use crate::config::SymbolConfig;
use aggregator::types::{PriceData, PriceSource};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SourceKind {
    Pyth,
    Switchboard,
}

#[derive(Clone)]
struct SourceHealth {
    consecutive_failures: u32,
    circuit_open_until: Option<Instant>,
}

#[derive(Clone)]
pub struct OracleManager {
    mode: String,
    pyth_client: PythClient,
    switchboard_client: SwitchboardClient,
    circuit_breaker_threshold: u32,
    circuit_breaker_cooldown_sec: u64,
    health: Arc<tokio::sync::Mutex<HashMap<(String, SourceKind), SourceHealth>>>,
}

impl OracleManager {
    pub fn new(
        mode: String,
        rpc_url: String,
        circuit_breaker_threshold: u32,
        circuit_breaker_cooldown_sec: u64,
    ) -> Self {
        Self {
            mode,
            pyth_client: PythClient::new(rpc_url.clone()),
            switchboard_client: SwitchboardClient::new(rpc_url),
            circuit_breaker_threshold,
            circuit_breaker_cooldown_sec,
            health: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        }
    }

    pub async fn fetch_sources(
        &self,
        symbol_cfg: &SymbolConfig,
        mock_price_decimal: &mut f64,
    ) -> Result<Vec<PriceData>, String> {
        match self.mode.as_str() {
            "mock" => Ok(mock_sources(symbol_cfg, mock_price_decimal)),
            "pyth" => {
                let mut out = Vec::new();
                if let Some(p) = self.try_source(SourceKind::Pyth, symbol_cfg).await? {
                    out.push(p);
                }
                if let Some(s) = self.try_source(SourceKind::Switchboard, symbol_cfg).await? {
                    out.push(s);
                }
                if out.is_empty() {
                    return Err("no oracle sources available".to_string());
                }
                Ok(out)
            }
            m => Err(format!("unknown mode {m}")),
        }
    }
}

impl OracleManager {
    async fn try_source(
        &self,
        source_kind: SourceKind,
        symbol_cfg: &SymbolConfig,
    ) -> Result<Option<PriceData>, String> {
        if self.is_circuit_open(&symbol_cfg.symbol, source_kind).await {
            return Ok(None);
        }
        let result = match source_kind {
            SourceKind::Pyth => self.pyth_client.read_price(symbol_cfg).await,
            SourceKind::Switchboard => self.switchboard_client.read_price(symbol_cfg).await,
        };
        match result {
            Ok(v) => {
                self.mark_success(&symbol_cfg.symbol, source_kind).await;
                Ok(v)
            }
            Err(e) => {
                self.mark_failure(&symbol_cfg.symbol, source_kind).await;
                Err(e)
            }
        }
    }

    async fn is_circuit_open(&self, symbol: &str, source_kind: SourceKind) -> bool {
        let mut map = self.health.lock().await;
        if let Some(h) = map.get_mut(&(symbol.to_string(), source_kind)) {
            if let Some(until) = h.circuit_open_until {
                if Instant::now() < until {
                    return true;
                }
                h.circuit_open_until = None;
                h.consecutive_failures = 0;
            }
        }
        false
    }

    async fn mark_success(&self, symbol: &str, source_kind: SourceKind) {
        let mut map = self.health.lock().await;
        map.insert(
            (symbol.to_string(), source_kind),
            SourceHealth {
                consecutive_failures: 0,
                circuit_open_until: None,
            },
        );
    }

    async fn mark_failure(&self, symbol: &str, source_kind: SourceKind) {
        let mut map = self.health.lock().await;
        let key = (symbol.to_string(), source_kind);
        let entry = map.entry(key).or_insert(SourceHealth {
            consecutive_failures: 0,
            circuit_open_until: None,
        });
        entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
        if entry.consecutive_failures >= self.circuit_breaker_threshold {
            entry.circuit_open_until =
                Some(Instant::now() + Duration::from_secs(self.circuit_breaker_cooldown_sec));
        }
    }
}

fn mock_sources(symbol_cfg: &SymbolConfig, mock_price_decimal: &mut f64) -> Vec<PriceData> {
    let expo = -2;
    let change = (rand::random::<f64>() - 0.5) * 0.01 * *mock_price_decimal;
    *mock_price_decimal = (*mock_price_decimal + change).max(0.01);

    let base_price = *mock_price_decimal;
    let pyth_price = base_price * (1.0 + (rand::random::<f64>() - 0.5) * 0.002);
    let internal_price = base_price * (1.0 + (rand::random::<f64>() - 0.5) * 0.003);
    let pyth_conf_dec = pyth_price * (0.005 + rand::random::<f64>() * 0.002);
    let internal_conf_dec = internal_price * (0.008 + rand::random::<f64>() * 0.003);

    let to_fixed = |d: f64| (d * 100.0).round() as i64;
    let to_conf_fixed = |d: f64| (d * 100.0).round() as u64;
    let now_ts = crate::unix_now_secs();

    let _ = symbol_cfg;
    vec![
        PriceData {
            price: to_fixed(pyth_price),
            confidence: to_conf_fixed(pyth_conf_dec),
            expo,
            timestamp: now_ts,
            source: PriceSource::Pyth,
        },
        PriceData {
            price: to_fixed(internal_price),
            confidence: to_conf_fixed(internal_conf_dec),
            expo,
            timestamp: now_ts,
            source: PriceSource::Internal,
        },
    ]
}
