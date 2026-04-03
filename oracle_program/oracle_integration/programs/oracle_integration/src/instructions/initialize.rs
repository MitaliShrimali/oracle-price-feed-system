use anchor_lang::prelude::*;
use crate::state::*;
use crate::constants::MAX_SYMBOL_LENGTH;

/// Context for initialize
#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(init, payer = user, space = 8 + OracleConfig::MAX_SIZE)]
    pub config: Account<'info, OracleConfig>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub system_program: Program<'info, System>,
}

/// Initialize the OracleConfig account
pub fn handler(
    ctx: Context<Initialize>,
    symbol: String,
    pyth_feed: Pubkey,
    switchboard_aggregator: Pubkey,
    max_staleness: i64,
    max_confidence: u64,
    max_deviation: u64,
) -> Result<()> {
    let config = &mut ctx.accounts.config;

    require!(symbol.len() <= MAX_SYMBOL_LENGTH, crate::error::OracleError::InvalidSymbol);
    require!(max_staleness > 0, crate::error::OracleError::ConsensusFailed);

    config.symbol = symbol;
    config.pyth_feed = pyth_feed;
    config.switchboard_aggregator = switchboard_aggregator;
    config.max_staleness = max_staleness; // seconds
    config.max_confidence = max_confidence; // bps
    config.max_deviation = max_deviation; // bps

    Ok(())
}
