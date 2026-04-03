use aggregator::consensus::validate_price_consensus;
use aggregator::types::{PriceData, PriceSource};

fn demo() {
    let prices = vec![
        PriceData {
            price: 1000,
            confidence: 10,
            expo: 0,
            timestamp: 0,
            source: PriceSource::Pyth,
        },
        PriceData {
            price: 1010,
            confidence: 100,
            expo: 0,
            timestamp: 0,
            source: PriceSource::Switchboard,
        },
    ];

    let consensus = validate_price_consensus(&prices, 200).unwrap(); // 2%
    println!("consensus_price={consensus}");
}

fn main() {
    demo();
}
