# Changelog

All notable changes to **QueryForge** will be documented in this file.

## [0.2.0] - 2026-12-28

### Added
- **Offline Query History (`qf-store`, `src-tauri`, `ui`)**:
  - Added SQLite `query_history` table (migration v3) recording every executed SQL script and stored routine with connection name, schema name, SQL text, row count, duration (`ms`), status, error message, and timestamp.
  - Added **Query History** workspace accessible from the Activity Bar even when no database connection is active, with Connection & Schema dropdown filters, SQL text search, expandable full SQL details, and one-click Copy SQL.
- **SQL Editor Default Schema Selector**:
  - Added a Default Schema dropdown directly in the SQL Editor toolbar to switch schemas without right-clicking in the Object Navigator.
- **Result Grid Column Header Context Menu**:
  - Added right-click context menu on column headers in `ResultGrid` with **Copy Column Name** (`Sao chép tên cột`) and toast confirmation.
- **Query Execution Feedback & Error Popup**:
  - Merged the bottom `Results` and `Output` tabs into one unified **Results** panel (showing `ResultGrid` on success with result sets, and `OutputPanel` on failure, cancellation, or non-result DML/DDL).
  - Added clear running indicators (button spinner, toolbar live elapsed badge, status bar indicator, and centered Results running card with Stop button).
  - Added completion toast notifications and an automatic Error Popup dialog displaying SQL error code, line number, message, and SQL preview.

### Fixed
- **Strict Popup Close Behavior**: Disabled closing dialogs via backdrop click or `Escape`; all popups now close only via explicit Close/Cancel buttons, header `×`, or after execution completes.
- **Stored Procedure Execution Dialog (`RoutineExecuteDialog.svelte`)**:
  - Fixed `structuredClone` `DataCloneError` on Svelte 5 `$state` proxies that prevented stored routines from executing.
  - Kept input fields empty initially with example/format shown in placeholders and hints, added a live running banner + spinner, and reduced dialog width from `720px` to `460px`.

## [0.1.0] - 2026-12-26

### Added
- **Core Backend (`qf-core`, `qf-store`, `qf-sql`, `qf-db`, `qf-transfer`)**:
  - Offline-first SQLite metadata store (`rusqlite` + migrations + automatic `.bak-<ver>` backup).
  - OS Keyring (`windows-native`, `apple-native`, `sync-secret-service`) and Argon2id + AES-256-GCM fallback vault with `zeroize` and secret redaction.
  - Hand-written MySQL lexer & `DELIMITER`-aware `StreamingSplitter`.
  - Standard TCP/IP, TLS/SSL, and pure-Rust `russh` SSH Tunnel with TOFU host-key verification and step-by-step connection diagnostics.
  - Multi-tab SQL execution with `KILL QUERY` cancellation, transaction control (`Auto-commit`, `Commit`, `Rollback`), and 512 MiB `ResultStore`.
  - Streaming MVCC snapshot Export/Import (`SQL`, `CSV`, `JSON`, `NDJSON`, `.gz`) and 8-step Schema Transfer Wizard (`CHECKSUM TABLE` verified across MySQL 8.0 → 8.4).
  - Users & Privileges manager with redacted SQL preview.
  - Visual Explain (`FORMAT=JSON/TREE/ANALYZE` with DML rollback safety), 17 offline bottleneck rules, and heuristic index recommendations.
  - ELK Web Worker ER Diagram with `SVG` / `PNG` export.
- **UI & UX (`ui/`, `src-tauri/`)**:
  - MySQL Workbench-style Home screen with folder-grouped connections and connection-scoped Workspace sidebar integrating Management tools + hierarchical `Schemas` tree.
  - Dedicated SQL Guide menu (`Thứ tự thực thi câu lệnh SQL`, standard query structure, EN/VI command reference).
  - Dedicated full-tab editor for Stored Procedures, Functions, and Views with GRANT-loss warning and `Apply` review flow.
  - 6 built-in themes, custom skins/fonts/backgrounds, EN/VI i18n, and 22 accessible UI components.
- **Packaging**:
  - Windows NSIS `.exe` installer (`embedBootstrapper`, EN/VI, `.sql` association) & Windows Portable `.zip`.
  - Linux `.deb`, `.rpm`, Arch `PKGBUILD`, desktop entry, and automated GitHub Release workflow (`.github/workflows/release.yml`).

### Fixed
- **Vite Production Client Build**: Removed empty `resolve.conditions` override in non-test mode (`ui/vite.config.ts`) so Svelte bundles the browser runtime instead of SSR server internals.
- **Tauri IPC BigInt Serialization**: Added `sanitizeIpcValue` in `ui/src/lib/ipc/client.ts` to convert `bigint` fields to JSON-safe `number` values while preserving `Channel` instances.
- **Windows Credential Persistence**: Enabled `windows-native` / `apple-native` / `sync-secret-service` features on `keyring` in `Cargo.toml`.
- **SQL Editor & Autocomplete**: Removed active-statement `opacity: 0.35` and vertical bar overlap, added clean `.cm-tooltip-autocomplete` styling (`position: fixed`), synced default schema to editor autocomplete, and sorted/filtered suggestions so exact table matches rank #1.
- **Execution Jank & Shortcuts**: Converted execution progress strip to a non-shifting overlay, captured registered shortcuts before CodeMirror's `defaultKeymap` (`Ctrl+Enter` no longer inserts blank lines), and allowed `Ctrl+F5` / `Ctrl+Shift+F5` past WebView hardening.
- **Context Menu Submenus**: Fixed nested submenu positioning (`isSubmenu`) and viewport clamping in `ContextMenu.svelte`.
