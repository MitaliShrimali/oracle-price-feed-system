use crate::types::PriceData;

#[derive(Debug, thiserror::Error)]
pub enum ConsensusError {
    #[error("no prices provided")]
    Empty,
    #[error("candidate median is zero")]
    CandidateMedianZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsensusResult {
    pub price: i64,
    pub confidence: u64,
}

fn deviation_within_bps(price: i64, candidate: i64, max_deviation_bps: u64) -> bool {
    let candidate_abs = (candidate as i128).abs() as u128;
    if candidate_abs == 0 {
        return false;
    }

    let diff_abs = (price as i128 - candidate as i128).abs() as u128;
    // diff_abs / candidate_abs <= max_deviation_bps / 10_000
    // => diff_abs * 10_000 <= candidate_abs * max_deviation_bps
    diff_abs
        .saturating_mul(10_000)
        <= candidate_abs.saturating_mul(max_deviation_bps as u128)
}

fn price_weight(p: &PriceData) -> f64 {
    // Smaller confidence (tighter interval) => larger weight.
    // We avoid infinities by clamping confidence to at least 1.
    let c = (p.confidence as f64).max(1.0);
    1.0 / c
}

/// Manipulation-resistant consensus:
/// - pick a *confidence-weighted* candidate
/// - drop sources that deviate too far from the candidate
/// - compute a final (unweighted) median from remaining sources
pub fn validate_price_consensus(
    prices: &[PriceData],
    max_deviation_bps: u64,
) -> Result<i64, ConsensusError> {
    Ok(validate_price_consensus_with_confidence(prices, max_deviation_bps)?.price)
}

/// Same consensus algorithm as `validate_price_consensus`, but also returns a
/// consensus confidence derived from the inlier sources.
pub fn validate_price_consensus_with_confidence(
    prices: &[PriceData],
    max_deviation_bps: u64,
) -> Result<ConsensusResult, ConsensusError> {
    if prices.is_empty() {
        return Err(ConsensusError::Empty);
    }

    // Confidence-weighted candidate
    let mut items: Vec<&PriceData> = prices.iter().collect();
    items.sort_by_key(|p| p.price);

    let total_weight: f64 = items.iter().map(|p| price_weight(*p)).sum();
    let half = total_weight / 2.0;
    let mut acc = 0.0;
    let mut candidate = items[0].price;
    for p in items.iter() {
        acc += price_weight(*p);
        if acc >= half {
            candidate = (*p).price;
            break;
        }
    }

    if candidate == 0 {
        return Err(ConsensusError::CandidateMedianZero);
    }

    // Outlier rejection relative to candidate.
    let mut remaining_prices: Vec<i64> = prices
        .iter()
        .filter(|p| deviation_within_bps(p.price, candidate, max_deviation_bps))
        .map(|p| p.price)
        .collect();

    let mut remaining_conf: Vec<u64> = prices
        .iter()
        .filter(|p| deviation_within_bps(p.price, candidate, max_deviation_bps))
        .map(|p| p.confidence)
        .collect();

    if remaining_prices.is_empty() {
        remaining_prices.push(candidate);
        let min_conf = prices.iter().map(|p| p.confidence).min().unwrap_or(0);
        remaining_conf.push(min_conf);
    }

    // Final consensus median (unweighted).
    remaining_prices.sort();
    remaining_conf.sort();

    let median_idx = remaining_prices.len() / 2;
    let consensus_price = remaining_prices[median_idx];
    let consensus_conf = remaining_conf[remaining_conf.len() / 2];

    Ok(ConsensusResult {
        price: consensus_price,
        confidence: consensus_conf,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PriceSource;

    fn p(price: i64, confidence: u64) -> PriceData {
        PriceData {
            price,
            confidence,
            expo: 0,
            timestamp: 0,
            source: PriceSource::Internal,
        }
    }

    #[test]
    fn consensus_accepts_close_prices() {
        let prices = vec![p(1000, 10), p(1010, 10)];
        let out = validate_price_consensus(&prices, 200).unwrap(); // 2%
        // Candidate ~= 1005, both within 2%, median => one of the middle values.
        assert!(out == 1000 || out == 1010);
    }

    #[test]
    fn consensus_rejects_far_outlier_by_confidence() {
        // Tight confidence on inlier; loose on outlier.
        let prices = vec![p(1000, 1), p(1200, 100)];
        let out = validate_price_consensus(&prices, 100).unwrap(); // 1%
        assert_eq!(out, 1000);
    }

    #[test]
    fn consensus_with_confidence_returns_reasonable_confidence() {
        let prices = vec![p(1000, 5), p(1010, 50)];
        let out = validate_price_consensus_with_confidence(&prices, 200).unwrap();
        assert!(out.confidence == 5 || out.confidence == 50);
    }

    #[test]
    fn flash_crash_single_source_is_filtered() {
        let prices = vec![p(100_000, 10), p(100_200, 12), p(80_000, 400)];
        let out = validate_price_consensus(&prices, 150).unwrap(); // 1.5%
        assert!(out >= 100_000 && out <= 100_200);
    }

    #[test]
    fn chaos_randomized_outlier_resistance() {
        for i in 0..300 {
            let base = 20_000 + (i % 17) as i64;
            let prices = vec![
                p(base, 6),
                p(base + 5, 8),
                p(base + 2, 7),
                p(base + 2_000, 2_000), // attacker outlier
            ];
            let out = validate_price_consensus(&prices, 200).unwrap();
            assert!(out >= base - 2 && out <= base + 8);
        }
    }
}

