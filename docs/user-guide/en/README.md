# QueryForge User Guide (English) (`P13-T08`)

## 1. Installation & Portable Mode
- **Windows**: Run the NSIS `.exe` installer (EN/VI selector, optional `.sql` file association) or extract the Portable `.zip` (contains `portable.flag` beside `queryforge.exe`, storing data in `./data/`).
- **Debian / Ubuntu / Mint / Zorin**: `sudo apt install ./queryforge_0.1.0_amd64.deb`
- **Fedora**: `sudo dnf install ./queryforge-0.1.0-1.x86_64.rpm`
- **Arch Linux**: Build and install with `makepkg -si` using `packaging/arch/PKGBUILD`.

## 2. Connections (TCP, TLS, SSH Tunnel)
- Organize connections into folders (up to 5 levels) on the **Home** screen (`MySQL Connections`).
- Supports `TCP/IP`, `TLS/SSL` (`Disabled`, `Preferred`, `Required`, `VerifyCA`, `VerifyIdentity`), and pure-Rust `SSH Tunnel` (password or private key) with TOFU host-key verification.
- Use **Test Connection** for step-by-step diagnostics (SSH -> Tunnel -> TCP -> TLS -> Auth -> Metadata).
- Connecting opens the unified **Connection Workspace**, integrating Management tools (`SQL Editor`, `Users & Privileges`, `Database Diagram`, `Schema Transfer`) and the hierarchical `Schemas` tree in the left sidebar.

## 3. SQL Editor, Execution & Results
- **Shortcuts**: `Ctrl+F5` (Execute All/Selection), `Ctrl+Enter` (Execute Current Statement), `Ctrl+Shift+F5` (Stop Query), `Ctrl+Shift+F` (Format SQL), `Ctrl+B` (Toggle Sidebar), `Ctrl+Shift+P` (Command Palette).
- **Schema-aware Autocomplete**: Automatically suggests tables, views, columns, and routines for the active schema.
- **Results Grid**: Virtualized scrolling, multi-column `Shift+Click` sorting, server-side pagination, inline cell editing with `Apply` conflict detection, Value Editor (Text/JSON/Hex), and quick CSV/JSON/SQL export.

## 4. Schema, Users, Explain, SQL Guide, Diagram & Transfer
- **Schema Navigator**: Inspect and edit Schemas, Tables, Views, Procedures, Functions, Triggers, Events via **Review SQL**. Stored Procedures, Functions, and Views open in dedicated full-size SQL Editor tabs with an **Apply** button.
- **Dedicated SQL Guide**: Open **SQL Guide** from the left Activity Bar to review SQL Query Execution Order (`1. FROM` → `9. LIMIT`), standard query structure, and searchable EN/VI command examples.
- **Import / Export**: Consistent MVCC snapshot streaming export (SQL/CSV/JSON/NDJSON + `.gz`) and streaming import with 100-row preview and `*.errors.csv`.
- **Users & Privileges**: Workbench-style account, limits, administrative roles, schema/table/column privileges, and MySQL 8 roles (redacted SQL preview).
- **Performance Analysis & SQL Guide**: `EXPLAIN FORMAT=JSON/TREE/ANALYZE` (DML wrapped in `START TRANSACTION` + `ROLLBACK`), 17-rule offline bottleneck detector, index suggestions, and offline EN/VI SQL Guide.
- **Database Diagram**: Read-only ER diagram with Web Worker ELK auto-layout, saved layouts, and SVG/PNG export.
- **Schema Transfer**: 8-step MySQL-to-MySQL compare, dependency-ordered DDL, streaming data copy, and `CHECKSUM TABLE` verification.

## 5. Data Storage & Security
- App metadata (`queryforge.db`) and logs live in `%APPDATA%\io.queryforge.app` (Windows), `~/.local/share/io.queryforge.app` (Linux), or `./data/` in portable mode.
- Passwords are stored in the OS Keyring (`Credential Manager` / `Secret Service`) or the AES-256-GCM + Argon2id encrypted vault. Clear stored secrets anytime via **Clear Secrets** on a connection.
