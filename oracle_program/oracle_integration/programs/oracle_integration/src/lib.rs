pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

use pyth_sdk_solana::load_price_feed_from_account_info;

pub use constants::*;
pub use error::*;
pub use instructions::*;
pub use state::*;

declare_id!("9nawxpDt7EHcGUfoNP9MJJ9DXfvmUcJ8pHFCFNrnUWSY");

#[program]
pub mod oracle_integration {
    use super::*;

    /// Initialize accounts or state
    pub fn initialize(
        ctx: Context<Initialize>,
        symbol: String,
        pyth_feed: Pubkey,
        switchboard_aggregator: Pubkey,
        max_staleness: i64,
        max_confidence: u64,
        max_deviation: u64,
    ) -> Result<()> {
        // Call the handler defined in instructions/initialize.rs
        initialize::handler(
            ctx,
            symbol,
            pyth_feed,
            switchboard_aggregator,
            max_staleness,
            max_confidence,
            max_deviation,
        )
    }

    /// Read price from Pyth (with staleness + confidence checks).
    pub fn get_pyth_price(ctx: Context<GetPythPrice>, price_feed: Pubkey) -> Result<PriceData> {
        require_keys_eq!(price_feed, ctx.accounts.config.pyth_feed, OracleError::PriceFeedNotFound);
        require_keys_eq!(
            ctx.accounts.pyth_price_feed.key(),
            price_feed,
            OracleError::PriceFeedNotFound
        );

        let price_feed =
            load_price_feed_from_account_info(&ctx.accounts.pyth_price_feed)
                .map_err(|_| OracleError::PriceFeedNotFound)?;

        let now_ts = Clock::get()?.unix_timestamp;
        require!(ctx.accounts.config.max_staleness >= 0, OracleError::ConsensusFailed);
        let max_staleness_u64 = ctx.accounts.config.max_staleness as u64;
        let p = price_feed
            .get_price_no_older_than(now_ts, max_staleness_u64)
            .ok_or(OracleError::PriceFeedNotFound)?;

        // Validate staleness.
        let publish_ts: i64 = p.publish_time as i64;
        let age = now_ts.saturating_sub(publish_ts);
        require!(age <= ctx.accounts.config.max_staleness, OracleError::ConsensusFailed);

        // Validate confidence interval (basis points check).
        validate_confidence_bps(p.price, p.conf, ctx.accounts.config.max_confidence)?;

        Ok(PriceData {
            price: p.price,
            confidence: p.conf,
            expo: p.expo,
            timestamp: publish_ts,
            source: PriceSource::Pyth,
        })
    }

    /// Read price from Switchboard (stub for now; implemented in next iteration).
    pub fn get_switchboard_price(
        ctx: Context<GetSwitchboardPrice>,
        aggregator: Pubkey,
    ) -> Result<PriceData> {
        require_keys_eq!(aggregator, ctx.accounts.config.switchboard_aggregator, OracleError::PriceFeedNotFound);
        require_keys_eq!(
            ctx.accounts.switchboard_aggregator.key(),
            aggregator,
            OracleError::PriceFeedNotFound
        );

        // Switchboard v2 aggregator parsing.
        // Note: We keep this logic strict: require a recent round and acceptable confidence.
        // `switchboard-solana` is pinned to solana-program v1.x types, while newer Anchor
        // toolchains may use a different AccountInfo wrapper. To avoid type mismatches,
        // deserialize directly from the account data bytes.
        let data = ctx
            .accounts
            .switchboard_aggregator
            .try_borrow_data()
            .map_err(|_| OracleError::PriceFeedNotFound)?;
        let agg = switchboard_solana::AggregatorAccountData::new_from_bytes(&data)
            .map_err(|_| OracleError::PriceFeedNotFound)?;

        let now_ts = Clock::get()?.unix_timestamp;

        // `get_result()` returns the current aggregated value (Switchboard decimal).
        let value = agg.get_result().map_err(|_| OracleError::PriceFeedNotFound)?;

        // Round timestamps: use latest confirmed round if available.
        let round = agg.latest_confirmed_round;
        let publish_ts: i64 = round.round_open_timestamp;
        let age = now_ts.saturating_sub(publish_ts);
        require!(age <= ctx.accounts.config.max_staleness, OracleError::ConsensusFailed);

        // Normalize Switchboard decimal into fixed-point integer + expo.
        // Switchboard stores `mantissa` with `scale` decimals (value = mantissa * 10^-scale).
        let mantissa: i128 = value.mantissa;
        let scale: u32 = value.scale;

        // We encode as: price_fixed = mantissa, expo = -(scale as i32)
        // This matches the Pyth-style (price * 10^expo).
        let expo: i32 = -(scale as i32);
        let price_i64: i64 = mantissa
            .try_into()
            .map_err(|_| OracleError::MathOverflow)?;

        // Switchboard doesn't provide a strict confidence interval like Pyth.
        // We approximate confidence using the aggregator's variance/standard deviation when present.
        // If variance is unavailable, default to zero and let the caller decide weighting.
        let confidence: u64 = agg
            .latest_confirmed_round
            .std_deviation
            .mantissa
            .unsigned_abs()
            .try_into()
            .map_err(|_| OracleError::MathOverflow)?;

        // Validate confidence interval (basis points check) when confidence > 0.
        if confidence > 0 {
            validate_confidence_bps(price_i64, confidence, ctx.accounts.config.max_confidence)?;
        }

        Ok(PriceData {
            price: price_i64,
            confidence,
            expo,
            timestamp: publish_ts,
            source: PriceSource::Switchboard,
        })
    }

    /// Validate consensus between Pyth and Switchboard
    pub fn validate_price_consensus(
        ctx: Context<ValidateConsensus>,
        prices: Vec<PriceData>,
    ) -> Result<u64> {
        require!(prices.len() >= 2, OracleError::InsufficientSources);
        let now_ts = Clock::get()?.unix_timestamp;
        let target_expo = prices[0].expo;
        for p in prices.iter() {
            require!(p.expo == target_expo, OracleError::ExponentMismatch);
            let age = now_ts.saturating_sub(p.timestamp);
            require!(age <= ctx.accounts.config.max_staleness, OracleError::StalePrice);
        }

        let max_deviation_bps = ctx.accounts.config.max_deviation;

        let consensus = weighted_candidate_median_and_filter(&prices, max_deviation_bps)?;
        require!(consensus >= 0, OracleError::ConsensusFailed);
        Ok(consensus as u64)
    }
}

const WEIGHT_SCALE: u128 = 1_000_000_000;

fn price_weight(confidence: u64) -> u128 {
    // Smaller confidence => larger weight.
    // Use a scaled reciprocal to keep everything in integer arithmetic.
    let denom = (confidence as u128).saturating_add(1);
    let w = WEIGHT_SCALE / denom;
    // Ensure weight is never zero.
    if w == 0 { 1 } else { w }
}

fn within_deviation_bps(price: i64, candidate: i64, max_deviation_bps: u64) -> bool {
    let candidate_abs = (candidate as i128).abs() as u128;
    if candidate_abs == 0 {
        return false;
    }
    let diff_abs = (price as i128 - candidate as i128).abs() as u128;

    // diff_abs / candidate_abs <= max_deviation_bps / 10_000
    diff_abs
        .saturating_mul(10_000)
        <= candidate_abs.saturating_mul(max_deviation_bps as u128)
}

fn validate_confidence_bps(price: i64, confidence: u64, max_confidence_bps: u64) -> Result<()> {
    let price_abs = (price as i128).abs() as u128;
    if price_abs == 0 {
        return Err(OracleError::ConsensusFailed.into());
    }

    let confidence_u128 = confidence as u128;
    // confidence / price <= max_confidence_bps / 10_000
    require!(
        confidence_u128.saturating_mul(10_000) <= price_abs.saturating_mul(max_confidence_bps as u128),
        OracleError::ConsensusFailed
    );

    Ok(())
}

fn weighted_candidate_median_and_filter(prices: &[PriceData], max_deviation_bps: u64) -> Result<i64> {
    if prices.is_empty() {
        return Err(OracleError::ConsensusFailed.into());
    }

    // Weighted candidate selection by confidence.
    let mut items: Vec<PriceData> = prices.to_vec();
    items.sort_by_key(|p| p.price);

    let total_weight: u128 = items.iter().map(|p| price_weight(p.confidence)).sum();
    let half = total_weight / 2;

    let mut acc: u128 = 0;
    let mut candidate: i64 = items[0].price;
    for p in items.iter() {
        acc = acc.saturating_add(price_weight(p.confidence));
        if acc >= half {
            candidate = p.price;
            break;
        }
    }

    if candidate == 0 {
        return Err(OracleError::ConsensusFailed.into());
    }

    // Outlier rejection relative to candidate.
    let mut remaining: Vec<i64> = prices
        .iter()
        .filter(|p| within_deviation_bps(p.price, candidate, max_deviation_bps))
        .map(|p| p.price)
        .collect();

    if remaining.is_empty() {
        remaining.push(candidate);
    }

    remaining.sort();
    // Upper median for even N (ensures consensus equals one of the inputs).
    Ok(remaining[remaining.len() / 2])
}

#[derive(Accounts)]
pub struct ReadPrice<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
}

#[derive(Accounts)]
pub struct GetPythPrice<'info> {
    pub config: Account<'info, OracleConfig>,
    /// CHECK: Pyth price feed account (validated by key checks in the handler).
    pub pyth_price_feed: AccountInfo<'info>,
}

#[derive(Accounts)]
pub struct GetSwitchboardPrice<'info> {
    pub config: Account<'info, OracleConfig>,
    /// CHECK: Switchboard aggregator account (validated by key checks in the handler).
    pub switchboard_aggregator: AccountInfo<'info>,
}

#[derive(Accounts)]
pub struct ValidateConsensus<'info> {
    #[account(mut)]
    pub config: Account<'info, OracleConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pd(price: i64, confidence: u64, ts: i64) -> PriceData {
        PriceData {
            price,
            confidence,
            expo: -2,
            timestamp: ts,
            source: PriceSource::Pyth,
        }
    }

    #[test]
    fn manipulation_outlier_rejected() {
        let prices = vec![pd(10_000, 10, 1), pd(9_990, 12, 1), pd(12_000, 500, 1)];
        let out = weighted_candidate_median_and_filter(&prices, 100).unwrap();
        assert!(out == 10_000 || out == 9_990);
    }

    #[test]
    fn low_confidence_source_gets_less_weight() {
        let prices = vec![pd(10_000, 1, 1), pd(10_040, 2000, 1), pd(10_010, 5, 1)];
        let out = weighted_candidate_median_and_filter(&prices, 100).unwrap();
        assert!(out == 10_000 || out == 10_010);
    }

    #[test]
    fn chaos_many_rounds_stays_in_band() {
        for i in 0..200 {
            let base = 50_000i64 + (i as i64 % 13);
            let inlier_a = pd(base, 8, 1);
            let inlier_b = pd(base + 10, 9, 1);
            let outlier = pd(base + 5_000, 9000, 1);
            let prices = vec![inlier_a, inlier_b, outlier];
            let out = weighted_candidate_median_and_filter(&prices, 150).unwrap();
            assert!(out >= base - 5 && out <= base + 20);
        }
    }
}
