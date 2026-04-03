use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriceSource {
    Pyth,
    Switchboard,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceData {
    /// Fixed-point integer price (units depend on `expo`)
    pub price: i64,
    /// Fixed-point confidence interval (same fixed-point units as `price`)
    pub confidence: u64,
    /// Exponent for fixed-point normalization (e.g. price = int * 10^expo)
    pub expo: i32,
    /// Unix timestamp (seconds)
    pub timestamp: i64,
    pub source: PriceSource,
}

