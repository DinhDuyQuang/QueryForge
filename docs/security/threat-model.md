# QueryForge 1.0 — STRIDE Security Review (`P13-T04`, `P13-T05`)

## 1. Threat Model & Mitigations

| Category | Asset / Vector | Mitigation in QueryForge |
|---|---|---|
| **Spoofing** | SSH server MITM | `HostKeyVerifier` TOFU (`known_hosts` SQLite table) rejects mismatched host keys (`Ssh.HostKeyMismatch`) until explicitly trusted by user. |
| **Tampering** | Local encrypted vault | AES-256-GCM authenticated encryption + Argon2id KDF; tampered ciphertext fails GCM tag (`Vault.Corrupted`). |
| **Tampering** | SQLite / `.sql` / `.gz` import | Atomic `.partial` -> `rename` writes; `StreamingSplitter` processes bounded chunks; file paths come strictly from native `tauri-plugin-dialog`. |
| **Repudiation / Audit** | User/Privilege changes | Never mutates `mysql.*` directly; all DDL/DCL goes through `Review SQL` preview (`IDENTIFIED BY '***'` redacted). |
| **Information Disclosure (K13)** | Passwords in logs, errors, UI | `SecretString` redacts `Debug`/`Display`; `AppError` redacts DSNs/passwords; `qf-sql::redact_sql_passwords` masks `IDENTIFIED BY`; zero plaintext secrets in SQLite. |
| **Information Disclosure (K12)** | Unsolicited telemetry / XSS | Offline-only CSP (`default-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; frame-src 'none'`); zero `{@html}` in Svelte components. |
| **Elevation / Injection** | SQL injection in generated DDL/DML | All identifiers quoted via `qf_sql::ddl::quote_ident`; string literals escaped via `quote_string`/`quote_single`; `unsafe_code = "forbid"` workspace-wide. |

## 2. Static Verification
- `unsafe_code = "forbid"` enforced in root `Cargo.toml`.
- `cargo clippy --workspace --all-targets -- -D warnings` passes with 0 warnings.
- `eslint` + `scripts/check-tokens.mjs` + `{@html}` scan clean.
