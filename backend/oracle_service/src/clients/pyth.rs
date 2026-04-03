use crate::config::SymbolConfig;
use aggregator::types::PriceData;
use aggregator::types::PriceSource;
use crate::price::confidence_bps;
use serde::Deserialize;

#[derive(Clone)]
pub struct PythClient {
    http: reqwest::Client,
}

impl PythClient {
    pub fn new(_rpc_url: String) -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }

    pub async fn read_price(&self, symbol_cfg: &SymbolConfig) -> Result<Option<PriceData>, String> {
        let _ = symbol_cfg.pyth_feed.as_deref();
        let url = match symbol_cfg.pyth_price_url.as_ref() {
            Some(v) if !v.trim().is_empty() => v,
            _ => return Ok(None),
        };
        let quote = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("pyth http request failed: {e}"))?
            .json::<PythQuote>()
            .await
            .map_err(|e| format!("pyth http json parse failed: {e}"))?;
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
            source: PriceSource::Pyth,
        }))
    }
}

#[derive(Debug, Deserialize)]
struct PythQuote {
    price: i64,
    confidence: u64,
    expo: i32,
    timestamp: i64,
}
