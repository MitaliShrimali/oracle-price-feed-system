use anchor_lang::prelude::*;

use crate::constants::MAX_SYMBOL_LENGTH;

/// Account to store oracle configuration
#[account]
pub struct OracleConfig {
    pub symbol: String,             // e.g. "BTCUSD"
    pub pyth_feed: Pubkey,          // Pyth price feed pubkey
    pub switchboard_aggregator: Pubkey, // Switchboard aggregator pubkey
    pub max_staleness: i64,         // max seconds allowed
    pub max_confidence: u64,        // confidence threshold (basis points)
    pub max_deviation: u64,         // deviation threshold (basis points)
}

impl OracleConfig {
    pub const MAX_SIZE: usize = 4 + MAX_SYMBOL_LENGTH // symbol (string prefix + max length)
        + 32                             // pyth_feed
        + 32                             // switchboard_aggregator
        + 8                              // max_staleness
        + 8                              // max_confidence
        + 8;                             // max_deviation
}

/// Serializable price payload used in instruction args/returns.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct PriceData {
    pub price: i64,            // price value
    pub confidence: u64,       // confidence interval
    pub expo: i32,             // exponent
    pub timestamp: i64,        // unix timestamp
    pub source: PriceSource,   // enum for source
}

/// Enum for price source
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum PriceSource {
    Pyth,
    Switchboard,
    Internal,
}
