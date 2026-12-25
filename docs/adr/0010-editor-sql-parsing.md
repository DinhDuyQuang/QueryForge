# ADR 0010 — Zero-IPC SQL Parsing & Context Analysis in the Editor (`P5-T03`)

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

The SQL Editor requires sub-2 ms statement detection at the cursor (`statementAt`, `statementsInRange`) and sub-100 ms completion context analysis (`analyzeSqlContext`) on every keystroke and cursor movement. Routing every cursor move over Tauri IPC would add serialization/async overhead.

## Decision

1. **`qf-sql` (Rust)** remains the canonical source of truth for MySQL lexing, `DELIMITER`-aware statement splitting, row-limit injection (`apply_row_limit`), pagination rewriting, and cursor context analysis (`analyze_context`). All backend execution and tests use `qf-sql` directly.
2. **`ui/src/lib/editor/sql-parser.ts` (TypeScript)** mirrors `qf-sql`'s lexer, `DELIMITER` splitter, `statementAt`, `statementsInRange`, and `analyzeSqlContext` directly in the webview with zero IPC round-trips and no `wasm-pack` build-chain dependency.
3. Both implementations are covered by matching unit test suites (`crates/qf-sql` and `ui/src/lib/editor/editor.test.ts`).

## Consequences

- Cursor-move statement highlighting and completion context resolution complete synchronously in < 1 ms in the browser thread without IPC latency or extra WASM toolchain setup on Windows/Linux.
- If `wasm-pack` is added in the future, `sql-parser.ts` can swap its internals to `qf-sql` WASM behind the exact same TypeScript API.
