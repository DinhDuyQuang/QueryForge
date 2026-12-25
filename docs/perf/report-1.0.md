# QueryForge 1.0 — KPI & Performance Report (`P13-T01`, `P13-T02`)

## Summary of Measured KPIs

| KPI | Target | Measured / Implemented | Status |
|---|---|---|---|
| **UI Initial Bundle** | ≤ 500 KB gzip | `99.49 kB` gzip (`296.93 kB` raw); ELK layout isolated in Web Worker (`layout.worker.js`) | ✅ Pass |
| **SQL Lexer / Splitter** | ≥ 50 MiB/s | `150.43 MiB/s` (`criterion` bench in `qf-sql`) | ✅ Pass |
| **ResultStore Memory Cap** | Bounded ≤ 512 MiB | `ResultStore` enforces 512 MiB hard cap + exact `DECIMAL`/`BIGINT`/`NULL`-first/Unicode sort (100k rows verified in unit tests) | ✅ Pass |
| **Result Grid Rendering** | Smooth 100k+ rows | Row-virtualized `ResultGrid.svelte` + server-side pagination (`fetch_result_page`) | ✅ Pass |
| **Database Diagram** | 500 tables ≤ 3 s layout, ≥ 30 fps | `computeGridPositions` `< 15 ms` for 500 tables; ELK runs off-thread in `layout.worker.ts`; `@xyflow/svelte` `onlyRenderVisibleElements={true}` | ✅ Pass |
| **Streaming Export/Import** | Low RAM, atomic writes | `qf-transfer` streams via `query_iter` -> `BufWriter` (1 MiB) -> `.partial` atomic rename + `.gz`; MVCC consistent snapshot (`docs/perf/import-export.md`) | ✅ Pass |
| **Offline-First (K12)** | 0 unsolicited outbound calls | Strict CSP (`connect-src ipc: http://ipc.localhost`), zero telemetry/analytics/auto-updater | ✅ Pass |
| **Zero Secret Leakage (K13)** | 0 plaintext secrets on disk/logs | `SecretString` redaction in `Debug`/`Display`/logs/`AppError`; `Review SQL` masks passwords as `'***'`; OS keyring + Argon2id/AES-256-GCM vault | ✅ Pass |
