# Phase 0 — Nền tảng & Spike kỹ thuật (≈ 6 d)

**Mục tiêu phase:** dựng bộ khung repo build được trên Windows + Linux, kiểm chứng sớm các thư viện rủi ro cao, chuẩn bị môi trường test và đo baseline hiệu năng.
**Điều kiện hoàn thành phase:** CI xanh trên `windows-latest` + `ubuntu-22.04`; spike SSH/MySQL đạt; `docker compose up` có MySQL 8.0/8.4/MariaDB/sshd; có báo cáo baseline.

---

### P0-T01 · Khởi tạo Cargo workspace & cấu trúc thư mục
- **Mục tiêu:** cấu trúc repo đúng mục 4.4 của Master Plan.
- **Phụ thuộc:** —
- **Thực hiện:**
  1. Tạo `Cargo.toml` workspace: `members = ["crates/*", "src-tauri"]`, `resolver = "2"`, `[workspace.package]` (edition 2021, license, version `0.1.0`), `[workspace.dependencies]` khóa phiên bản dùng chung (`tokio`, `serde`, `thiserror`, `tracing`...).
  2. Tạo 5 crate rỗng `qf-core`, `qf-store`, `qf-sql`, `qf-db`, `qf-transfer` (`cargo new --lib`), mỗi crate có `lib.rs` với doc comment nêu trách nhiệm.
  3. `rust-toolchain.toml` (stable, components `rustfmt`, `clippy`), `rustfmt.toml`, `clippy.toml`; `[workspace.lints]`: `unsafe_code = "forbid"` (trừ khi có ADR), `clippy::unwrap_used = "warn"` ngoài test.
  4. `[profile.release]`: `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"` (ghi ADR về tác động tới crash log); `opt-level = 3`.
  5. `.gitignore` (target, node_modules, dist, *.db), `.editorconfig`, `LICENSE` (cần bạn chọn license), cập nhật `README.md`.
- **File:** `Cargo.toml`, `rust-toolchain.toml`, `crates/*/Cargo.toml`, `crates/*/src/lib.rs`.
- **Tiêu chí chấp nhận:** `cargo build --workspace` và `cargo clippy --workspace -- -D warnings` pass trên Windows & Linux.
- **Kiểm thử:** chạy lệnh trên ở cả 2 OS (CI ở P0-T03).
- **Ước lượng:** 0.5 d

### P0-T02 · Scaffold Tauri 2 + Svelte 5 + TypeScript
- **Mục tiêu:** app trống chạy được, cửa sổ hiển thị "QueryForge".
- **Phụ thuộc:** P0-T01
- **Thực hiện:**
  1. Tạo `ui/` bằng Vite template `svelte-ts`; dùng **pnpm** (lockfile `pnpm-lock.yaml`), `"type": "module"`, TS `strict: true`, `noUncheckedIndexedAccess: true`.
  2. Tạo `src-tauri/` (Tauri 2): `tauri.conf.json` với `identifier = "io.queryforge.app"` (cần bạn xác nhận), `productName = "QueryForge"`, `build.frontendDist = "../ui/dist"`, `devUrl = http://localhost:5173`.
  3. Cấu hình cửa sổ: kích thước mặc định 1280×800, `minWidth 960`, `minHeight 600`, `decorations: true` (ADR: dùng title bar của OS cho ổn định trên Linux; tự vẽ title bar để lại cân nhắc sau).
  4. Công cụ chất lượng cho UI: ESLint (flat config) + `eslint-plugin-svelte`, Prettier + `prettier-plugin-svelte`, `svelte-check`, Vitest + `@testing-library/svelte`.
  5. Scripts: `pnpm dev`, `pnpm build`, `pnpm lint`, `pnpm check`, `pnpm test`; `cargo tauri dev` chạy được.
  6. Gỡ mọi plugin/feature mặc định không dùng (mục 13.2), chỉ giữ `tauri-plugin-dialog`.
- **File:** `ui/package.json`, `ui/vite.config.ts`, `ui/tsconfig.json`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/capabilities/default.json`.
- **Tiêu chí chấp nhận:** `cargo tauri dev` mở cửa sổ trên Windows 11 & Ubuntu 22.04; `cargo tauri build --no-bundle` thành công.
- **Kiểm thử:** smoke test thủ công 2 OS; `pnpm check && pnpm lint && pnpm test` pass.
- **Ước lượng:** 1 d

### P0-T03 · CI pipeline (GitHub Actions)
- **Mục tiêu:** mọi PR được kiểm tra tự động trên cả hai OS.
- **Phụ thuộc:** P0-T02
- **Thực hiện:**
  1. `ci.yml` matrix `[windows-latest, ubuntu-22.04]`: cài Rust (cache `Swatinem/rust-cache`), Node LTS + pnpm (cache), trên Linux cài `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev build-essential libssl-dev`.
  2. Các job: `fmt` → `clippy -D warnings` → `cargo test --workspace` → `pnpm lint/check/test` → `cargo tauri build --no-bundle`.
  3. Job `integration` (chỉ Ubuntu): dùng service containers MySQL 8.0/8.4 + sshd (P0-T06), chạy `cargo test -p qf-db -p qf-transfer --features it`.
  4. Job `audit`: `cargo deny check` (licenses, advisories, bans, sources), `pnpm audit --prod`.
  5. Job `ts-bindings`: sinh lại type `ts-rs` và fail nếu `git diff` khác (P1-T07).
- **File:** `.github/workflows/ci.yml`, `deny.toml`.
- **Tiêu chí chấp nhận:** CI xanh trên nhánh chính; thời gian chạy (có cache) ≤ 15 phút.
- **Kiểm thử:** tạo PR thử có lỗi fmt → CI fail đúng job.
- **Ước lượng:** 1 d *(phụ thuộc Open Question 2)*

### P0-T04 · Tài liệu quy trình: ADR, DoD, PR template
- **Mục tiêu:** cụ thể hóa quy trình B1–B8 (mục 14) thành công cụ dùng hằng ngày.
- **Phụ thuộc:** —
- **Thực hiện:**
  1. `docs/adr/0000-template.md`: Bối cảnh · Phương án (≥2) · Tiêu chí đánh giá (đúng đắn, hiệu năng, bảo mật, bảo trì, tác động) · Quyết định · Hệ quả.
  2. Ghi ADR 0001–0008 cho các quyết định D1–D8/T1–T9 đã chốt.
  3. `docs/process/definition_of_done.md` (copy bảng DoD mục 5 Master Plan + checklist chi tiết).
  4. `.github/pull_request_template.md`: các mục B1 Phân tích / B2–B3 Phương án & đánh giá / Tác động module / Test đã chạy / Regression.
  5. `CONTRIBUTING.md`: quy ước commit (Conventional Commits), đặt tên nhánh, cách chạy test.
- **Tiêu chí chấp nhận:** có đủ các file; ADR 0001–0008 được bạn review.
- **Ước lượng:** 0.5 d

### P0-T05 · Spike kỹ thuật: `mysql_async` + `russh` + `KILL QUERY`
- **Mục tiêu:** kiểm chứng các giả định rủi ro trước khi xây dựng tiếp (mục 15.2: xác minh, không suy diễn).
- **Phụ thuộc:** P0-T01, P0-T06
- **Thực hiện** (code spike nằm ở `spikes/`, không merge vào crate chính):
  1. Kết nối MySQL 8.0 & 8.4 với `caching_sha2_password`: (a) qua TLS; (b) không TLS (kiểm tra cơ chế lấy RSA public key); (c) `mysql_native_password` (8.0).
  2. Streaming `SELECT` 1 triệu dòng bằng `query_iter` → đo thời gian và RAM đỉnh.
  3. Multi-result-set: `CALL` procedure trả về 2 SELECT; script nhiều câu.
  4. `SELECT SLEEP(30)` trên conn A, `KILL QUERY <A.id()>` từ conn B → A nhận lỗi 1317 và **vẫn dùng tiếp được**.
  5. SSH tunnel bằng `russh`: xác thực password; key ed25519, RSA (OpenSSH format), key PEM có passphrase; `channel_open_direct_tcpip` → chạy MySQL qua tunnel; kiểm tra host key (known_hosts).
  6. `keyring` trên Windows và Ubuntu (GNOME) + trường hợp không có Secret Service (container) → xác nhận lỗi trả về để kích hoạt fallback.
  7. Viết báo cáo `docs/spikes/0001-db-ssh.md`: kết quả, giới hạn, số đo, quyết định giữ hay đổi thư viện.
- **Tiêu chí chấp nhận:** cả 7 mục có kết quả đo; mục nào fail thì có phương án thay thế kèm ADR (ví dụ đổi sang `ssh2`).
- **Ước lượng:** 1.5 d

### P0-T06 · Test fixtures (Docker)
- **Mục tiêu:** môi trường integration test tái lập được.
- **Phụ thuộc:** —
- **Thực hiện:**
  1. `tests/fixtures/docker-compose.yml`: `mysql80` (mysql:8.0, port 33080), `mysql84` (mysql:8.4, 33084), `mariadb11` (mariadb:11, 33110), `sshd` (openssh-server, `AllowTcpForwarding yes`, user có password + authorized key, port 2222), dùng chung network để sshd thấy các host mysql.
  2. Seed: `sakila`, `world` (sample DB của Oracle, kiểm tra license trước khi đưa vào repo; nếu không phù hợp thì tải về trong script), cùng schema `qf_test` tự viết có đủ: mọi kiểu dữ liệu MySQL, FK chéo schema, view lồng nhau, procedure IN/OUT/INOUT, function, trigger, event, bảng không có PK, tên định danh có ký tự đặc biệt/Unicode/backtick.
  3. `tests/fixtures/gen-large.rs` (bin): sinh bảng 1M/10M dòng để chạy benchmark.
  4. Tạo user test với các mức quyền khác nhau (full, read-only, no-privilege) phục vụ P3/P9.
  5. Script `scripts/fixtures-up.ps1` và `.sh`.
- **Tiêu chí chấp nhận:** `docker compose up -d` → mọi service healthy; seed chạy idempotent.
- **Ước lượng:** 1 d *(phụ thuộc Open Question 3)*

### P0-T07 · Baseline hiệu năng & máy tham chiếu
- **Mục tiêu:** có số đo gốc để chốt các chỉ tiêu K1–K13.
- **Phụ thuộc:** P0-T02, P0-T05
- **Thực hiện:** ghi cấu hình máy tham chiếu (CPU/RAM/SSD/OS); đo cold start, RAM, CPU idle của app trống trên Windows & Linux; đo `mysqldump`/`mysql` trên dataset 1 GB làm mốc K10/K11; ghi `docs/perf/baseline.md`; đề xuất điều chỉnh ngưỡng nếu cần.
- **Tiêu chí chấp nhận:** bảng K1–K13 được chốt kèm số baseline.
- **Ước lượng:** 0.5 d

---

# Phase 1 — Core backend (≈ 8 d)

**Mục tiêu phase:** các dịch vụ nền dùng chung: mô hình lỗi, lưu trữ, secrets, logging, settings, task/progress, quy ước IPC, lexer SQL.
**Điều kiện hoàn thành:** coverage `qf-core`, `qf-store`, `qf-sql` ≥ 80 %; không có secret nào xuất hiện trong log/DB (test tự động).

---

### P1-T01 · Mô hình lỗi thống nhất `AppError`
- **Mục tiêu:** mọi lỗi tới UI đều có `code` ổn định + `params` để dịch (EN/VI) + thông tin kỹ thuật gốc.
- **Thực hiện:**
  1. `qf-core::error`: `#[derive(thiserror::Error, Serialize)] struct AppError { code: ErrorCode, params: BTreeMap<String,String>, detail: Option<String>, source_kind: SourceKind }`.
  2. `ErrorCode` enum theo nhóm: `Conn.*`, `Ssh.*`, `Tls.*`, `Auth.*`, `Sql.*` (kèm mã lỗi MySQL + SQLSTATE), `Io.*`, `Store.*`, `Secret.*`, `Task.Cancelled`, `Validation.*`, `Internal`.
  3. `From<mysql_async::Error>`, `From<russh::Error>`, `From<std::io::Error>`, `From<rusqlite::Error>` → map sang code phù hợp; **không đưa password/connection string vào `detail`**.
  4. Serialize sang TS (ts-rs); UI có hàm `t(error.code, error.params)`.
- **File:** `crates/qf-core/src/error.rs`.
- **Tiêu chí chấp nhận:** mọi Tauri command trả về `Result<T, AppError>`; test map lỗi cho ≥ 15 mã lỗi MySQL phổ biến.
- **Kiểm thử:** unit test bảng mapping; test redaction (`detail` không chứa chuỗi password đã inject).
- **Ước lượng:** 1 d

### P1-T02 · Lưu trữ ứng dụng SQLite (`qf-store`)
- **Mục tiêu:** lưu cấu hình bền vững, có transaction, có migration.
- **Thực hiện:**
  1. Vị trí: Windows `%APPDATA%\QueryForge\queryforge.db`; Linux `$XDG_DATA_HOME/queryforge/queryforge.db` (lấy qua Tauri path API, truyền vào `qf-store`). Linux: thư mục `0700`, file `0600`.
  2. `PRAGMA journal_mode=WAL; foreign_keys=ON; busy_timeout=3000`.
  3. Migration V1 (`rusqlite_migration`): `folders(id, parent_id, name, sort_order)`, `connections(id UUID, folder_id, name, method, host, port, username, ssh_host, ssh_port, ssh_user, ssh_auth, ssh_key_path, tls_mode, tls_ca/cert/key paths, default_schema, row_limit, secret_ref, color, sort_order, created_at, updated_at)`, `editor_tabs(...)` (P5-T12), `settings(key, value_json)`, `diagram_layouts(...)` (P11), `known_hosts(host, port, key_type, fingerprint, added_at)`.
  4. Repository API đồng bộ chạy trên `spawn_blocking`; một `Mutex<Connection>` (đủ cho ứng dụng 1 người dùng; ghi lý do trong ADR).
  5. Backup tự động trước khi chạy migration (`queryforge.db.bak-<ver>`).
- **Tiêu chí chấp nhận:** CRUD có test; migration chạy trên DB rỗng và DB phiên bản cũ; DB hỏng → app báo lỗi rõ ràng, đề nghị khôi phục từ bản backup.
- **Kiểm thử:** unit test với DB in-memory; test file permission trên Linux.
- **Ước lượng:** 1.5 d

### P1-T03 · Secrets: keyring + vault dự phòng
- **Mục tiêu:** mật khẩu MySQL, mật khẩu SSH, passphrase SSH key **không bao giờ lưu plaintext** (mục 13.1).
- **Thực hiện:**
  1. Trait nội bộ `SecretBackend { get, set, delete }`, có 2 implementation: `KeyringBackend` (crate `keyring`, service `QueryForge`, account `conn:<uuid>:<kind>`) và `VaultBackend`.
  2. Vault: file `secrets.vault`; khóa dẫn xuất bằng **Argon2id** (m=64 MiB, t=3, p=1; salt 16 B ngẫu nhiên); mã hóa **AES-256-GCM** (nonce 96-bit ngẫu nhiên cho mỗi lần ghi); header có version + tham số KDF; dùng `zeroize` cho khóa/plaintext trong bộ nhớ.
  3. Chọn backend: khởi động thử keyring (đọc/ghi một khóa probe) → lỗi thì chuyển vault và hỏi đặt master password; người dùng cũng có thể chủ động chọn vault trong Settings.
  4. Chế độ cho từng connection: *Lưu vào keyring/vault* hoặc *Luôn hỏi khi kết nối* (không lưu).
  5. Không đưa secret lên UI sau khi đã lưu (UI chỉ thấy `has_password: bool`); khi Edit, ô password để trống nghĩa là giữ nguyên.
  6. SSH key: chỉ lưu **đường dẫn** file key; passphrase lưu như một secret.
- **Tiêu chí chấp nhận:** sau khi chạy E2E, quét `queryforge.db`, log, settings không thấy chuỗi password test (K13); vault sai master password → lỗi `Secret.BadMasterPassword`, không crash.
- **Kiểm thử:** unit test vault (round-trip, sai mật khẩu, file bị sửa → GCM tag fail); integration test keyring trên CI Windows; Linux dùng `dbus-run-session` + `gnome-keyring`.
- **Ước lượng:** 1.5 d

### P1-T04 · Logging cục bộ có redaction
- **Thực hiện:** `tracing` + `tracing-appender` (rotate hằng ngày, giữ 7 file, ≤ 10 MB mỗi file) ghi vào thư mục log của app; level mặc định `info`; type `Secret<String>` có `Debug`/`Display` in `***`; **không log nội dung SQL ở level info** (chỉ log ở `trace` khi người dùng bật); menu "Open log folder". Không có telemetry/crash upload.
- **Tiêu chí chấp nhận:** test inject password vào mọi đường lỗi → log không chứa.
- **Ước lượng:** 0.5 d

### P1-T05 · Settings service
- **Thực hiện:** struct `Settings` có version và giá trị mặc định: `ui.language="en"`, `ui.theme`, `ui.skin`, `ui.font_family`, `ui.font_size`, `editor.font_family/size/tab_size/word_wrap/line_numbers`, `grid.show_row_numbers=true`, `grid.auto_count_total=true`, `grid.count_timeout_s=10`, `query.default_row_limit=1000`, `query.stop_on_error=true`, `output.pinned=false`, `security.secret_backend`. Lưu vào bảng `settings`; command `get_settings`/`update_settings(patch)`; phát event `settings-changed`; validate giá trị (range cỡ chữ...).
- **Tiêu chí chấp nhận:** đổi setting → UI cập nhật ngay, không cần khởi động lại; giá trị sai bị từ chối với `Validation.*`.
- **Ước lượng:** 0.5 d

### P1-T06 · TaskManager: tiến trình, hủy, trạng thái (nền cho mục 12)
- **Mục tiêu:** một cơ chế chung cho connect/query/import/export.
- **Thực hiện:**
  1. `TaskId`, `TaskKind {Connect, Query, Export, Import, Transfer, Count}`, `TaskState {Queued, Running, Cancelling, Completed, Failed, Cancelled}`.
  2. `Progress { percent: Option<f32> /* None = indeterminate */, phase: PhaseCode, done: u64, total: Option<u64>, message_code, elapsed_ms }`.
  3. Mỗi task có `CancellationToken` (tokio-util); throttle event progress ≤ 10 lần/giây để không làm ngập IPC.
  4. Gửi tới UI qua `tauri::ipc::Channel<TaskEvent>` của từng task + store toàn cục `tasks` (Task Center ở status bar).
  5. Task bị panic → bắt lại bằng `JoinHandle`, chuyển `Failed(Internal)`.
- **Tiêu chí chấp nhận:** test task giả lập: progress đơn điệu tăng, hủy giữa chừng → `Cancelled` trong ≤ 200 ms.
- **Ước lượng:** 1 d

### P1-T07 · Quy ước IPC & sinh type TypeScript
- **Thực hiện:** module `src-tauri/src/commands/*` chia theo feature; mọi DTO `#[derive(Serialize, Deserialize, TS)]` với `#[ts(export)]` → `ui/src/lib/ipc/bindings/`; wrapper `ui/src/lib/ipc/client.ts` có typed `invoke` và chuẩn hóa `AppError`; file quy ước `docs/process/ipc.md` (đặt tên `snake_case`, không gửi secret ra UI, dữ liệu lớn dùng Channel/phân trang).
- **Tiêu chí chấp nhận:** CI job `ts-bindings` phát hiện được khi type lệch.
- **Ước lượng:** 0.5 d

### P1-T08 · `qf-sql`: lexer & statement splitter (nền cho P5, P8)
- **Mục tiêu:** tách câu lệnh MySQL chính xác, dùng chung cho editor, import, transfer.
- **Thực hiện:**
  1. Lexer thủ công (không regex), giữ offset byte/char: token `Keyword/Ident/QuotedIdent(`...`)/String('..', "..", có escape \ và '' )/Number/Comment(-- , #, /* */)/VersionComment(/*!80000 ... */)/Operator/Delimiter/Whitespace/Variable(@x, @@x)`.
  2. Xử lý đúng: `-- ` bắt buộc có khoảng trắng sau theo cú pháp MySQL; `#` comment; chuỗi trên nhiều dòng; `\'` trong chuỗi; `sql_mode` `ANSI_QUOTES`/`NO_BACKSLASH_ESCAPES` (là tham số của lexer).
  3. Splitter: lệnh client `DELIMITER xx` (đầu dòng, không phân biệt hoa thường); thân `BEGIN ... END` của `CREATE PROCEDURE/FUNCTION/TRIGGER/EVENT` khi **không** đổi delimiter (giống Workbench: yêu cầu DELIMITER, nhưng phát hiện để cảnh báo).
  4. API: `split(text) -> Vec<Statement{range, text, kind}>`, `statement_at(text, cursor)`, iterator streaming cho file lớn (`impl Read`, buffer theo chunk) dùng ở import.
  5. Hiệu năng: không cấp phát cho token (dùng slice); mục tiêu ≥ 100 MB/s.
- **Tiêu chí chấp nhận:** ≥ 150 test case (chuỗi chứa `;`, comment lồng, DELIMITER `$$`/`//`, version comment, Unicode, CRLF); fuzz (`cargo fuzz`) 30 phút không panic; benchmark `criterion` đạt mục tiêu.
- **Ước lượng:** 2 d
