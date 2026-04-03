use anchor_lang::prelude::*;

#[error_code]
pub enum OracleError {
    #[msg("Invalid symbol length")]
    InvalidSymbol,

    #[msg("Price feed not found")]
    PriceFeedNotFound,

    #[msg("Consensus validation failed")]
    ConsensusFailed,

    #[msg("Math overflow occurred")]
    MathOverflow,

    #[msg("Insufficient oracle sources")]
    InsufficientSources,

    #[msg("Price data is stale")]
    StalePrice,

    #[msg("Exponent mismatch across sources")]
    ExponentMismatch,
}
