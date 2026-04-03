use aggregator::types::PriceData;
use rust_decimal::Decimal;

pub fn normalize_prices_to_expo(mut prices: Vec<PriceData>, target_expo: i32) -> Vec<PriceData> {
    for p in prices.iter_mut() {
        if p.expo == target_expo {
            continue;
        }
        let diff = p.expo - target_expo;
        if diff >= 0 {
            if let Some(mul) = pow10_i128(diff as i32) {
                p.price = (p.price as i128).saturating_mul(mul) as i64;
                p.confidence = (p.confidence as i128).saturating_mul(mul) as u64;
            }
        } else {
            let div = pow10_i128((-diff) as i32).unwrap_or(1);
            p.price = (p.price as i128 / div) as i64;
            p.confidence = (p.confidence as i128 / div) as u64;
        }
        p.expo = target_expo;
    }
    prices
}

fn pow10_i128(exp: i32) -> Option<i128> {
    if exp < 0 {
        return None;
    }
    let mut acc: i128 = 1;
    for _ in 0..exp {
        acc = acc.checked_mul(10)?;
    }
    Some(acc)
}

pub fn fixed_to_decimal_string(value_fixed: i128, expo: i32) -> String {
    // price = fixed * 10^expo
    if expo >= 0 {
        let mul = pow10_i128(expo).unwrap_or(1);
        let v = value_fixed.saturating_mul(mul);
        Decimal::from_i128_with_scale(v, 0u32).to_string()
    } else {
        let scale = (-expo) as u32;
        // Decimal stores i128 with scale.
        Decimal::from_i128_with_scale(value_fixed, scale).to_string()
    }
}

pub fn fixed_to_decimal_string_u64(value_fixed: u64, expo: i32) -> String {
    fixed_to_decimal_string(value_fixed as i128, expo)
}

pub fn confidence_bps(price_fixed: i64, confidence_fixed: u64) -> Option<u64> {
    let price_abs = (price_fixed as i128).abs() as u128;
    if price_abs == 0 {
        return None;
    }
    let conf = confidence_fixed as u128;
    // (conf * 10_000) / price_abs
    let bps = conf.saturating_mul(10_000) / price_abs;
    Some(bps as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aggregator::types::{PriceData, PriceSource};

    #[test]
    fn converts_fixed_to_decimal_for_negative_expo() {
        let out = fixed_to_decimal_string(12345, -2);
        assert_eq!(out, "123.45");
    }

    #[test]
    fn computes_confidence_bps() {
        // 0.5% confidence => 50 bps.
        let bps = confidence_bps(10_000, 50).unwrap();
        assert_eq!(bps, 50);
    }

    #[test]
    fn normalizes_source_exponents() {
        let prices = vec![
            PriceData {
                price: 12345,
                confidence: 10,
                expo: -2,
                timestamp: 1,
                source: PriceSource::Pyth,
            },
            PriceData {
                price: 123450,
                confidence: 100,
                expo: -3,
                timestamp: 1,
                source: PriceSource::Internal,
            },
        ];
        let out = normalize_prices_to_expo(prices, -2);
        assert_eq!(out[0].expo, -2);
        assert_eq!(out[1].expo, -2);
        assert_eq!(out[0].price, out[1].price);
    }
}

