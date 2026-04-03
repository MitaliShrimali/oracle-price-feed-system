use crate::config::SymbolConfig;
use crate::price::confidence_bps;
use aggregator::types::{PriceData, PriceSource};
use serde::Deserialize;

#[derive(Clone, Default)]
pub struct SwitchboardClient {
    http: reqwest::Client,
}

impl SwitchboardClient {
    pub fn new(_rpc_url: String) -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }

    pub async fn read_price(&self, symbol_cfg: &SymbolConfig) -> Result<Option<PriceData>, String> {
        let _ = symbol_cfg.switchboard_aggregator.as_deref();
        let url = match symbol_cfg.switchboard_price_url.as_ref() {
            Some(v) if !v.trim().is_empty() => v,
            _ => return Ok(None),
        };

        let quote = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("switchboard http request failed: {e}"))?
            .json::<SwitchboardQuote>()
            .await
            .map_err(|e| format!("switchboard http json parse failed: {e}"))?;
        let now_ts = crate::unix_now_secs();
        if now_ts.saturating_sub(quote.timestamp) > symbol_cfg.max_staleness_sec {
            return Ok(None);
        }
        if confidence_bps(quote.price, quote.confidence).unwrap_or(u64::MAX) > symbol_cfg.max_confidence_bps {
            return Ok(None);
        }
        Ok(Some(PriceData {
            price: quote.price,
            confidence: quote.confidence,
            expo: quote.expo,
            timestamp: quote.timestamp,
            source: PriceSource::Switchboard,
        }))
    }
}

#[derive(Debug, Deserialize)]
struct SwitchboardQuote {
    price: i64,
    confidence: u64,
    expo: i32,
    timestamp: i64,
}
