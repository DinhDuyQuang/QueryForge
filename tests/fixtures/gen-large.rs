//! Benchmark data generator for QueryForge (`tests/fixtures/gen-large.rs`).
//!
//! Generates 1M or 10M synthetic rows in `qf_test.large_bench` using a fast
//! deterministic PRNG and multi-row `INSERT` batches piped to `mysql` CLI or
//! `stdout` for import/export/grid benchmarks (P0-T06, P0-T07, P8, P13).
//!
//! Usage (compile & run standalone with `rustc -O tests/fixtures/gen-large.rs`):
//! ```sh
//! rustc -O tests/fixtures/gen-large.rs -o target/gen-large
//! ./target/gen-large 1000000 | docker exec -i qf-mysql84 mysql -uroot -pqf_root_pass qf_test
//! ```

use std::env;
use std::io::{self, BufWriter, Write};

fn main() -> io::Result<()> {
    let rows: u64 = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    let stdout = io::stdout();
    let mut out = BufWriter::with_capacity(1024 * 1024, stdout.lock());

    writeln!(
        out,
        "CREATE TABLE IF NOT EXISTS `qf_test`.`large_bench` (
  `id` BIGINT UNSIGNED NOT NULL,
  `category` TINYINT UNSIGNED NOT NULL,
  `amount` DECIMAL(12,2) NOT NULL,
  `code` VARCHAR(24) NOT NULL,
  `payload` VARCHAR(128) NOT NULL,
  `created_at` DATETIME NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_category` (`category`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;"
    )?;

    writeln!(out, "TRUNCATE TABLE `qf_test`.`large_bench`;")?;
    writeln!(out, "SET autocommit=0;")?;

    let batch_size: u64 = 2000;
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;

    let mut i: u64 = 1;
    while i <= rows {
        let end = (i + batch_size - 1).min(rows);
        write!(
            out,
            "INSERT INTO `qf_test`.`large_bench` (`id`,`category`,`amount`,`code`,`payload`,`created_at`) VALUES "
        )?;

        for id in i..=end {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;

            let cat = (state % 50) as u8;
            let cents = state % 100_000;
            let day = (state % 28) + 1;
            let hour = (state >> 8) % 24;
            let min = (state >> 16) % 60;

            if id > i {
                out.write_all(b",")?;
            }
            write!(
                out,
                "({id},{cat},{}.{:02},'CODE-{:08X}','Benchmark payload row {id} for QueryForge','2026-12-{day:02} {hour:02}:{min:02}:00')",
                cents / 100,
                cents % 100,
                (state & 0xFFFF_FFFF) as u32
            )?;
        }
        writeln!(out, ";")?;

        if (end % 100_000) == 0 || end == rows {
            writeln!(out, "COMMIT;")?;
        }
        i = end + 1;
    }

    writeln!(out, "SET autocommit=1;")?;
    out.flush()
}
