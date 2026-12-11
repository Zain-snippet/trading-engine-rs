use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};
use trading_engine_core::now_rfc3339_seconds;

use crate::PersistenceError;

/// Column order matching Python `paperbot.journal.FIELDS`.
pub const JOURNAL_FIELDS: &[&str] = &[
    "ts_utc",
    "event",
    "symbol",
    "side",
    "qty",
    "price",
    "ref_price",
    "stop",
    "equity",
    "pnl",
    "r_multiple",
    "order_id",
    "client_id",
    "details",
];

/// One structured row written to the CSV journal, matching `paperbot.journal.Journal.write`.
/// All fields are `Option<String>` so the CSV writer can emit empty cells for omitted fields,
/// preserving the Python journal's column layout exactly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub ts_utc: String,
    pub event: String,
    pub symbol: String,
    pub side: Option<String>,
    pub qty: Option<String>,
    pub price: Option<String>,
    pub ref_price: Option<String>,
    pub stop: Option<String>,
    pub equity: Option<String>,
    pub pnl: Option<String>,
    pub r_multiple: Option<String>,
    pub order_id: Option<String>,
    pub client_id: Option<String>,
    pub details: Option<String>,
}

impl JournalEntry {
    /// Creates a minimal entry with a UTC timestamp and event name.
    #[must_use]
    pub fn now(event: impl Into<String>) -> Self {
        let ts = now_rfc3339_seconds();
        Self {
            ts_utc: ts,
            event: event.into(),
            ..Default::default()
        }
    }

    pub fn with_symbol(mut self, sym: impl Into<String>) -> Self {
        self.symbol = sym.into();
        self
    }

    pub fn with_side(mut self, side: impl Into<String>) -> Self {
        self.side = Some(side.into());
        self
    }

    pub fn with_qty(mut self, qty: f64) -> Self {
        self.qty = Some(format!("{qty}"));
        self
    }

    pub fn with_price(mut self, price: f64) -> Self {
        self.price = Some(format!("{price}"));
        self
    }

    pub fn with_ref_price(mut self, price: f64) -> Self {
        self.ref_price = Some(format!("{price}"));
        self
    }

    pub fn with_stop(mut self, stop: f64) -> Self {
        self.stop = Some(format!("{stop:.2}"));
        self
    }

    pub fn with_equity(mut self, equity: f64) -> Self {
        self.equity = Some(format!("{equity:.2}"));
        self
    }

    pub fn with_pnl(mut self, pnl: f64) -> Self {
        self.pnl = Some(format!("{pnl:.4}"));
        self
    }

    pub fn with_r_multiple(mut self, r: f64) -> Self {
        self.r_multiple = Some(format!("{r:.3}"));
        self
    }

    pub fn with_order_id(mut self, id: impl Into<String>) -> Self {
        self.order_id = Some(id.into());
        self
    }

    pub fn with_client_id(mut self, id: impl Into<String>) -> Self {
        self.client_id = Some(id.into());
        self
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    fn as_row(&self) -> Vec<Option<String>> {
        vec![
            Some(self.ts_utc.clone()),
            Some(self.event.clone()),
            Some(self.symbol.clone()),
            self.side.clone(),
            self.qty.clone(),
            self.price.clone(),
            self.ref_price.clone(),
            self.stop.clone(),
            self.equity.clone(),
            self.pnl.clone(),
            self.r_multiple.clone(),
            self.order_id.clone(),
            self.client_id.clone(),
            self.details.clone(),
        ]
    }
}

/// Returns true when a CSV header exactly matches the documented column
/// layout. Extra, missing, or reordered columns are rejected so a corrupt or
/// foreign file is never parsed as a valid journal.
fn header_matches(headers: &csv::StringRecord) -> bool {
    headers.len() == JOURNAL_FIELDS.len()
        && headers
            .iter()
            .zip(JOURNAL_FIELDS.iter())
            .all(|(found, expected)| found == *expected)
}

/// Append-only CSV trade journal matching `paperbot.journal.Journal`.
/// Creates the file with a header row on first open.
#[derive(Debug)]
pub struct Journal {
    path: PathBuf,
}

impl Journal {
    /// Opens or creates the journal CSV. Writes the header if the file is new or
    /// was left empty by an interrupted header write.
    ///
    /// A non-empty journal must already carry the exact documented header. The
    /// header is never inferred from the first data row: doing so would silently
    /// drop a row and could make the restart outbox replay append it a second
    /// time.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, PersistenceError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let needs_header = match fs::metadata(&path) {
            Ok(metadata) => metadata.len() == 0,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(error) => return Err(error.into()),
        };
        if needs_header {
            // Append instead of truncate: if another process wrote a byte
            // between the metadata check and this open, existing data is never
            // destroyed. The normal single-writer lock prevents that race.
            let file = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)?;
            let mut writer = csv::WriterBuilder::new()
                .has_headers(false)
                .from_writer(file);
            writer.write_record(JOURNAL_FIELDS)?;
            writer.flush()?;
            let file = writer
                .into_inner()
                .map_err(|error| PersistenceError::Io(error.into_error()))?;
            file.sync_all()?;
        } else {
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(true)
                .from_path(&path)?;
            let headers = reader.headers()?;
            if !header_matches(headers) {
                return Err(PersistenceError::JournalHeader(path));
            }
        }
        Ok(Self { path })
    }

    /// Appends one entry to the CSV journal and flushes it to durable storage.
    pub fn write(&self, entry: &JournalEntry) -> Result<(), PersistenceError> {
        let file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)?;
        let mut writer = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(file);
        let owned: Vec<Option<String>> = entry.as_row();
        let row: Vec<&str> = owned
            .iter()
            .map(|cell| cell.as_deref().unwrap_or(""))
            .collect();
        writer.write_record(&row)?;
        writer.flush()?;
        let file = writer
            .into_inner()
            .map_err(|error| PersistenceError::Io(error.into_error()))?;
        file.sync_all()?;
        Ok(())
    }

    /// Returns whether an identical row is already present. Used by the
    /// state/journal outbox so a crash between the journal write and the state
    /// acknowledgement does not duplicate an event on restart.
    pub fn contains(&self, entry: &JournalEntry) -> Result<bool, PersistenceError> {
        Ok(self.read_all()?.iter().any(|existing| existing == entry))
    }

    /// Returns all rows as `JournalEntry` values (skips the header).
    pub fn read_all(&self) -> Result<Vec<JournalEntry>, PersistenceError> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .from_path(&self.path)?;
        if !header_matches(reader.headers()?) {
            return Err(PersistenceError::JournalHeader(self.path.clone()));
        }
        let mut entries = Vec::new();
        for result in reader.records() {
            let record = result?;
            let get = |i: usize| -> Option<String> {
                record.get(i).filter(|s| !s.is_empty()).map(str::to_owned)
            };
            entries.push(JournalEntry {
                ts_utc: get(0).unwrap_or_default(),
                event: get(1).unwrap_or_default(),
                symbol: get(2).unwrap_or_default(),
                side: get(3),
                qty: get(4),
                price: get(5),
                ref_price: get(6),
                stop: get(7),
                equity: get(8),
                pnl: get(9),
                r_multiple: get(10),
                order_id: get(11),
                client_id: get(12),
                details: get(13),
            });
        }
        Ok(entries)
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn test_dir(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // The Windows clock is coarse enough that parallel tests can observe
        // the same nanosecond value, so include a monotonic counter.
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "te-{name}-{}-{unique}-{sequence}",
            std::process::id()
        ))
    }

    #[test]
    fn creates_header_and_roundtrips_entries() {
        let dir = test_dir("journal-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.csv");

        let j = Journal::open(&path).unwrap();
        let entry = JournalEntry::now("fill")
            .with_symbol("ETH/USDT")
            .with_side("buy")
            .with_qty(1.25)
            .with_price(2_000.0)
            .with_stop(1_920.0)
            .with_equity(10_000.0)
            .with_client_id("dceETH123")
            .with_details("entry fee~2.5");
        j.write(&entry).unwrap();

        let rows = j.read_all().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].symbol, "ETH/USDT");
        assert_eq!(rows[0].side.as_deref(), Some("buy"));
        assert_eq!(rows[0].qty.as_deref(), Some("1.25"));
        assert_eq!(rows[0].client_id.as_deref(), Some("dceETH123"));
        assert_eq!(rows[0].pnl, None);
    }

    #[test]
    fn appends_across_multiple_opens() {
        let dir = test_dir("journal-append");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("j.csv");

        for i in 0..3 {
            let j = Journal::open(&path).unwrap();
            j.write(&JournalEntry::now(format!("event{i}"))).unwrap();
        }

        let j = Journal::open(&path).unwrap();
        let rows = j.read_all().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].event, "event0");
        assert_eq!(rows[2].event, "event2");
    }

    #[test]
    fn journal_entry_has_expected_field_count() {
        let entry = JournalEntry::now("test");
        assert_eq!(entry.as_row().len(), JOURNAL_FIELDS.len());
    }

    #[test]
    fn zero_length_journal_is_repaired_before_appending() {
        let dir = test_dir("journal-empty");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.csv");
        fs::write(&path, b"").unwrap();

        let journal = Journal::open(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("ts_utc,event,symbol,"));

        journal
            .write(&JournalEntry::now("fill").with_symbol("ETH/USDT"))
            .unwrap();
        let rows = journal.read_all().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].symbol, "ETH/USDT");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn headerless_journal_with_data_is_rejected_instead_of_dropping_a_row() {
        let dir = test_dir("journal-no-header");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.csv");

        // Write a valid data row without the expected header, as an interrupted
        // or foreign writer might.
        let entry = JournalEntry::now("fill").with_symbol("ETH/USDT");
        let owned = entry.as_row();
        let row: Vec<&str> = owned
            .iter()
            .map(|cell| cell.as_deref().unwrap_or(""))
            .collect();
        let mut writer = csv::WriterBuilder::new()
            .has_headers(false)
            .from_path(&path)
            .unwrap();
        writer.write_record(&row).unwrap();
        writer.flush().unwrap();
        drop(writer);

        let error = Journal::open(&path).unwrap_err();
        assert!(matches!(error, PersistenceError::JournalHeader(_)));
        // The rejected file is left untouched for operator recovery.
        assert!(fs::read_to_string(&path).unwrap().contains("ETH/USDT"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unexpected_journal_header_is_rejected() {
        let dir = test_dir("journal-bad-header");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.csv");
        fs::write(&path, "ts_utc,event\n").unwrap();

        let error = Journal::open(&path).unwrap_err();
        assert!(matches!(error, PersistenceError::JournalHeader(_)));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn read_all_rejects_a_header_that_changed_after_open() {
        let dir = test_dir("journal-runtime-header");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.csv");
        let journal = Journal::open(&path).unwrap();

        // Simulate an external truncation/rewrite between open and replay.
        fs::write(&path, b"").unwrap();
        let error = journal.read_all().unwrap_err();
        assert!(matches!(error, PersistenceError::JournalHeader(_)));
        let _ = fs::remove_dir_all(dir);
    }
}
