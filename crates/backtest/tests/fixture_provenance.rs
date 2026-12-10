//! Integrity checks for the checked-in BTC fixture and its provenance record.
//!
//! The original Python project's parquet files are not available, so this
//! fixture was reconstructed from Binance public archives. These checks prove
//! that the committed CSV still matches the recorded checksum, size, row count,
//! and boundary timestamps, which is the strongest verification possible
//! without the reference checkout. They do not replace a live Python parity
//! run.

use std::path::PathBuf;

use sha2::{Digest, Sha256};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

#[test]
fn btc_fixture_matches_its_recorded_provenance() {
    let csv_path = fixture_dir().join("BTCUSDT_4h_2020-01_2026-11-25.csv");
    let provenance_path = fixture_dir().join("BTCUSDT_4h_2020-01_2026-11-25.csv.provenance.json");

    let csv = std::fs::read(&csv_path).expect("committed BTC fixture must exist");
    let provenance: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&provenance_path).expect("provenance record must exist"),
    )
    .expect("provenance record must be valid JSON");

    let expected_sha = provenance["csv_sha256"]
        .as_str()
        .expect("provenance must record the CSV SHA-256");
    let actual_sha = format!("{:x}", Sha256::digest(&csv));
    assert_eq!(actual_sha, expected_sha, "fixture checksum drifted");

    let expected_bytes = provenance["csv_bytes"]
        .as_u64()
        .expect("provenance must record the CSV size");
    assert_eq!(csv.len() as u64, expected_bytes, "fixture size drifted");

    let text = String::from_utf8(csv).expect("fixture must be UTF-8");
    let rows: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(rows[0], "time,open,high,low,close,volume");
    assert_eq!(
        rows.len() as u64 - 1,
        provenance["row_count"]
            .as_u64()
            .expect("provenance must record the row count"),
        "fixture row count drifted"
    );
    assert!(
        rows[1].starts_with(
            &provenance["range_start_utc"]
                .as_str()
                .unwrap()
                .replace('T', " ")[..19]
        ),
        "first bar must start at the recorded range start"
    );
    assert!(
        rows.last().unwrap().starts_with(
            &provenance["last_open_time_utc"]
                .as_str()
                .unwrap()
                .replace('T', " ")[..19]
        ),
        "last bar must match the recorded last open time"
    );

    // Every data row must be a complete, timestamp-ordered OHLCV record.
    let mut previous = String::new();
    for row in &rows[1..] {
        let fields: Vec<&str> = row.split(',').collect();
        assert_eq!(fields.len(), 6, "malformed fixture row: {row}");
        assert!(
            previous.is_empty() || fields[0] > previous.as_str(),
            "fixture timestamps must increase: {previous} then {}",
            fields[0]
        );
        for value in &fields[1..] {
            let parsed: f64 = value.parse().expect("OHLCV values must be numeric");
            assert!(
                parsed.is_finite() && parsed >= 0.0,
                "invalid value: {value}"
            );
        }
        previous = fields[0].to_owned();
    }
}
