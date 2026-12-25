# QueryForge

**QueryForge** is an offline-first, high-performance MySQL administration and SQL Editor desktop application for Windows and Linux, built with **Tauri 2 (Rust)** and **Svelte 5 (TypeScript)**.

## Key Features (v0.1.0)

- **MySQL Workbench-style Home & Connection Workspace**: Folder-grouped connection profiles on a clean Home screen; connection-scoped sidebar integrating Management tools and hierarchical `Schemas → Tables / Views / Routines / Triggers / Events` navigation.
- **Secure Connectivity**: Standard TCP/IP, TLS/SSL (`Disabled`, `Preferred`, `Required`, `VerifyCA`, `VerifyIdentity`), and pure-Rust `russh` SSH Tunnel with TOFU host-key verification. Credentials are stored in the OS Keyring (Windows Credential Manager / Linux Secret Service) or an Argon2id + AES-256-GCM fallback vault.
- **SQL Editor & Results Grid**: CodeMirror 6 editor with schema-aware autocomplete, dedicated full-tab editing for Stored Procedures / Functions / Views, virtualized Results Grid with multi-column sorting, server-side pagination, inline cell editing, and CSV/JSON/SQL quick export.
- **Performance Analysis & Dedicated SQL Guide**: `EXPLAIN FORMAT=JSON/TREE/ANALYZE` (DML safely wrapped in `START TRANSACTION` + `ROLLBACK`), 17 offline bottleneck rules, index suggestions, and an offline EN/VI SQL Guide featuring SQL Query Execution Order and standard query templates.
- **Database Diagram, Users & Transfer**: ELK Web Worker ER Diagram (`SVG`/`PNG` export), Workbench-style Users & Privileges manager, streaming MVCC snapshot Import/Export (`.sql`, `.csv`, `.json`, `.ndjson`, `.gz`), and 8-step MySQL-to-MySQL Schema Transfer Wizard.

## Keyboard Shortcuts

- `Ctrl+F5`: Execute All / Selection
- `Ctrl+Enter`: Execute Current Statement
- `Ctrl+Shift+F5`: Stop Running Query
- `Ctrl+Shift+F`: Format SQL
- `Ctrl+B`: Toggle Sidebar
- `Ctrl+Shift+P`: Command Palette

## Architecture Overview

- `crates/qf-core` — Domain models, unified `AppError`, `TaskManager`, progress reporting, and settings.
- `crates/qf-store` — Local SQLite persistence (`rusqlite` + migrations), OS keyring (`windows-native`, `sync-secret-service`), and AES-256-GCM/Argon2id fallback vault.
- `crates/qf-sql` — Hand-written MySQL lexer, `DELIMITER`-aware splitter, classifier, `LIMIT` injector, `DEFINER` stripper, and cursor context analyzer.
- `crates/qf-db` — `mysql_async` client, pure-Rust `russh` SSH tunnel, `SessionManager`, query executor, metadata reader, privilege manager, and offline EXPLAIN rule engine.
- `crates/qf-transfer` — Streaming SQL/CSV/JSON import and export engine, schema diffing, and schema transfer.
- `src-tauri/` — Tauri 2 desktop host, IPC commands, channels, and minimal capabilities.
- `ui/` — Svelte 5 + TypeScript + CodeMirror 6 frontend.

## Build & Packaging

```powershell
# UI checks & production bundle
pnpm --dir ui install --frozen-lockfile
pnpm --dir ui lint
pnpm --dir ui check
pnpm --dir ui test
pnpm --dir ui build

# Rust workspace tests
cargo test --workspace

# Windows NSIS installer & Portable ZIP
pnpm --dir ui exec tauri build --bundles nsis
powershell -ExecutionPolicy Bypass -File .\scripts\package-portable.ps1
```

## Documentation

- Changelog: [CHANGELOG.md](CHANGELOG.md)
- User Guide: [English](docs/user-guide/en/README.md) · [Tiếng Việt](docs/user-guide/vi/README.md)
- Release & Acceptance Matrix: [docs/acceptance/1.0.md](docs/acceptance/1.0.md)
- Master Plan & Progress: [docs/plan/00_master_plan.md](docs/plan/00_master_plan.md) · [docs/plan/PROGRESS.md](docs/plan/PROGRESS.md)
- Architecture Decision Records: `docs/adr/`

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
