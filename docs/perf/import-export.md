# QueryForge Import & Export Architecture & Safety (`P8-T13`)

## Streaming Pipeline

- **Export (`qf-transfer::export`):**
  - Opens a dedicated standalone job connection (`SessionManager::open_job_connection`) reusing the session's SSH tunnel and TLS configuration.
  - Uses MVCC consistent snapshot (`SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ; START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY;`) — **never** `LOCK TABLES` or `FLUSH TABLES WITH READ LOCK`.
  - Streams rows via `mysql_async::Conn::query_iter` into a `BufWriter` (1 MiB buffer) and optional `flate2::write::GzEncoder`, writing to `<target>.partial` and atomically renaming to `<target>` on completion. Cancellation/error removes `.partial` and rolls back the snapshot.
  - Multi-row `INSERT` statements are batched up to `max_packet_bytes` (default 1 MiB) and exclude `GENERATED` columns.
- **Import (`qf-transfer::import`):**
  - Opens a dedicated job connection and applies strictly `SET SESSION` overrides (`foreign_key_checks`, `unique_checks`), restoring original session values on exit (never `SET GLOBAL` or `LOCK TABLES`).
  - SQL/SQL.GZ streams through `qf_sql::StreamingSplitter` (64 KiB bounded buffer, `DELIMITER`-aware).
  - CSV/JSON/NDJSON streams in batches of `batch_rows` (default 1,000) with per-batch transactions and `*.errors.csv` reporting.

## Concurrency & Correctness Verification

Verified in `crates/qf-transfer/tests/transfer_it.rs`:
- Concurrent uncommitted `UPDATE` on Tab A does not block export and is invisible to the snapshot.
- `CHECKSUM TABLE` matches 100% after SQL dump -> import round-trip.
- `@@GLOBAL.foreign_key_checks` remains untouched before and after import.
- CSV export -> 100-row preview -> batch import preserves quotes, newlines, and UTF-8/emoji.
