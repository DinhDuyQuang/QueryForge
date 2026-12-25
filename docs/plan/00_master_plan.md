# QueryForge — Kế hoạch thực hiện tổng thể (Master Plan)

> Nguồn yêu cầu: `E:\Personal\prompt\QueryForge_Requirements.md` (16 mục).
> Repo: `e:\Personal\Sources\QueryForge` (hiện chỉ có `README.md` — dự án bắt đầu từ đầu).
> Tài liệu này là **bản tổng quan**. Task chi tiết từng phase nằm trong các file phase (liên kết ở mục 8).

## 1. Mục tiêu

Xây dựng **QueryForge** — công cụ quản trị MySQL + SQL Editor desktop (Windows & Linux) với trải nghiệm tương đương MySQL Workbench, giao diện hiện đại, nhỏ gọn, ưu tiên hiệu năng, bảo mật, hoạt động **offline**.

### 1.1. Quyết định đã chốt (theo câu trả lời của bạn)

| # | Chủ đề | Quyết định |
|---|--------|-----------|
| D1 | Framework | **Tauri 2**: core Rust + UI web (TypeScript) |
| D2 | CSDL | **MySQL 8.0 & 8.4 LTS** chính thức; MariaDB 10.11/11.x *best-effort* (không chặn release) |
| D3 | Secrets | **OS keyring** (Windows Credential Manager / Linux Secret Service); fallback **vault AES-256-GCM + Argon2id master password** |
| D4 | Đóng gói | Windows **NSIS `.exe`** + bản **portable `.zip`**; `.deb` (Ubuntu/Zorin/Mint/Debian); `.rpm` (Fedora); **PKGBUILD + `.pkg.tar.zst`** (Arch). Không AppImage |
| D5 | Schema Transfer | MySQL → MySQL (server/schema → server/schema), có so sánh & chọn đối tượng, tùy chọn kèm dữ liệu |
| D6 | Diagram | Reverse-engineer, **read-only**: bảng/cột/FK, kéo thả, auto-layout, zoom, export PNG/SVG, single & multi-schema |
| D7 | Import/Export | **Engine Rust tự viết** (streaming, consistent snapshot, connection riêng), không phụ thuộc `mysqldump` |
| D8 | Phân tích query | `EXPLAIN` / `EXPLAIN FORMAT=JSON` / `EXPLAIN ANALYZE` + Visual Explain + rule engine offline + gợi ý index. Không AI |
| D9 | Tài liệu | Tiếng Việt (thuật ngữ kỹ thuật giữ tiếng Anh); sau khi duyệt lưu vào `docs/` |
| D10 | Nguồn lực | 1 developer + AI agent; ước lượng theo **ngày công (d)**, không deadline |

### 1.2. Quyết định kỹ thuật tôi đề xuất (cần bạn xác nhận)

| # | Chủ đề | Đề xuất | Lý do |
|---|--------|--------|-------|
| T1 | UI framework | **Svelte 5 + TypeScript + Vite** | Không virtual DOM, bundle nhỏ, reactivity chi tiết → ít CPU/RAM hơn React; phù hợp mục 13.2 |
| T2 | Editor | **CodeMirror 6** (`@codemirror/lang-sql`, dialect MySQL) | Nhẹ hơn Monaco nhiều (~300 KB so với ~3–5 MB), module hóa, API autocomplete/keymap linh hoạt, hỗ trợ văn bản lớn tốt |
| T3 | MySQL driver | **`mysql_async`** (Rust thuần, tokio) | Streaming kết quả, có `Conn::id()` để `KILL QUERY`, hỗ trợ `caching_sha2_password`, TLS (rustls), LOCAL INFILE handler |
| T4 | SSH | **`russh`** (Rust thuần) | Không cần OpenSSL/libssh2 (C) → build cross-platform đơn giản; hỗ trợ `direct-tcpip` tunnel, password & key (OpenSSH/PEM, passphrase) |
| T5 | Lưu trữ app | **SQLite** qua `rusqlite` (bundled) + `rusqlite_migration` | Một file, transactional, phù hợp autosave phiên làm việc |
| T6 | Định dạng SQL | `sql-formatter` (TS, dialect `mysql`) | Thư viện trưởng thành; chạy phía UI nên không phải gọi IPC |
| T7 | Diagram | `@xyflow/svelte` + `elkjs` (chạy trong Web Worker) | Hỗ trợ sẵn pan/zoom/drag, chỉ render phần đang hiển thị; ELK cho bố cục có hướng chất lượng cao |
| T8 | Hợp đồng IPC | `ts-rs` sinh type TypeScript từ struct Rust | Giữ type Rust ↔ TS đồng bộ, CI phát hiện khi lệch |
| T9 | Result grid | **Tự viết virtualized grid** (DOM virtualization theo hàng & cột) | Cần kiểm soát hiệu năng, context menu, sửa cell, hiển thị type; các thư viện grid lớn thì nặng hoặc tính phí |
| T10 | TLS MySQL | Có tab **SSL** (Disabled/Preferred/Required/Verify CA/Verify Identity) dù yêu cầu không ghi | `caching_sha2_password` (mặc định của MySQL 8) và kết nối an toàn qua mạng cần TLS (mục 13.1) |
| T11 | Trường bổ sung | SSH **Port** (mặc định 22), SSH **Key Passphrase**, **Default Schema** (tùy chọn) | Thiếu những trường này thì không kết nối được với khóa có passphrase hoặc SSH chạy port khác 22 |
| T12 | Đối tượng export bổ sung | Checkbox **Triggers** và **Events** | Thiếu trigger thì bản dump không khôi phục đúng logic của bảng ("đối tượng liên quan" — mục 5.1) |

## 2. User Review Required

> [!IMPORTANT]
> **Ngữ nghĩa phím tắt.** Đề xuất:
> - `Ctrl+F5`: thực thi **vùng đang chọn**; nếu không chọn gì thì thực thi **toàn bộ script** trong tab (nhiều câu).
> - `Ctrl+Enter`: thực thi **câu lệnh tại con trỏ** (bổ sung, giống Workbench).
> - `Ctrl+S`: lần đầu **mở hộp thoại Save** (`.sql`); nếu tab đã gắn với file thì ghi đè luôn. `Ctrl+Shift+S` luôn mở hộp thoại (Save As).
> - `Ctrl+D`: nhân bản dòng (ghi đè hành vi mặc định *select next occurrence* của CodeMirror).
> - Chặn các phím của WebView: `F5`/`Ctrl+R` (reload), `Ctrl+P` (in), `Ctrl+Shift+I` (devtools, chỉ chặn ở bản release).

> [!IMPORTANT]
> **"Progress %" khi thực thi query (mục 12).** MySQL **không cung cấp phần trăm hoàn thành** cho một câu lệnh đơn đang chạy. Đề xuất cách đo trung thực:
> - Script nhiều câu: `% = số câu đã xong / tổng số câu`.
> - Một câu: chia giai đoạn (gửi → server xử lý (*indeterminate*, có đồng hồ thời gian) → fetch `rows_fetched / row_limit`).
> - Kết nối: chia bước có trọng số (SSH connect → SSH auth → mở tunnel → TCP → handshake/TLS → auth → init session).
> - Export: số dòng đã xử lý / ước lượng (`information_schema.TABLES.TABLE_ROWS`, có thể chuyển sang `COUNT(*)` chính xác). Import: byte đã đọc / kích thước file.

> [!WARNING]
> **Tổng số dòng "100 / 9.267" (mục 7.3)** cần chạy thêm `SELECT COUNT(*) FROM (<query>) AS qf_c` trên **connection riêng**, chạy nền và có thể hủy. Với bảng lớn, câu này có thể tốn tài nguyên → đề xuất setting *"Tự động đếm tổng số dòng"* (mặc định BẬT, timeout 10 s; quá thời gian thì hiển thị `100 / ?` kèm nút "Đếm"). Phân trang dùng `LIMIT offset, n` nên **kết quả có thể không ổn định nếu query không có `ORDER BY`** → UI sẽ cảnh báo.

> [!WARNING]
> **Mô tả parameter của Stored Procedure (mục 10).** MySQL **không có comment cho từng parameter**. Đề xuất: (1) mô tả lấy từ quy ước `@param <tên> <mô tả>` trong `ROUTINE_COMMENT` hoặc block comment đầu thân routine; (2) nếu không có thì tự sinh mô tả từ kiểu dữ liệu, chiều IN/OUT/INOUT, định dạng và ví dụ.

> [!CAUTION]
> **Windows code signing.** Installer chưa ký sẽ bị SmartScreen cảnh báo. Cần chứng chỉ code-signing (trả phí) nếu muốn hết cảnh báo. Kế hoạch có sẵn bước ký (P14), nhưng chạy được khi chưa có chứng chỉ.

## 3. Open Questions

> [!IMPORTANT]
> 1. **WebView2 & cài đặt offline:** Windows 10/11 cập nhật đều đã có WebView2. Đề xuất installer chính dùng `embedBootstrapper` (nhỏ, nhưng **cần Internet nếu máy chưa có WebView2**), và phát hành thêm biến thể **offline installer** (+~130 MB) cho máy không có mạng. Bạn đồng ý không?
> 2. **CI/CD:** Repo có dùng **GitHub Actions** không? (Kế hoạch giả định có; nếu không thì thay bằng script build cục bộ hoặc chạy trong Docker.)
> 3. **Docker:** Máy phát triển có Docker (Desktop) để chạy MySQL 8.0/8.4 + SSH server cho integration test không?
> 4. **Hành vi Pin của Output panel:** Đề xuất: *chưa ghim* → panel tự mở khi thực thi query và tự thu gọn khi người dùng quay lại gõ trong editor; *đã ghim* → panel luôn mở, giữ kích thước, không tự thu gọn. Có đúng ý bạn không?
> 5. **Bộ icon riêng:** Tự thiết kế toàn bộ (~90 icon SVG, lưới 16 px, nét 1.5 px) **hay** dựng trên một bộ mã nguồn mở license ISC/MIT rồi tùy biến, đồng thời tự vẽ các icon chuyên biệt (schema, table, view, procedure, function, index, PK/FK, trigger...)? Đề xuất cách thứ hai (nhanh hơn, vẫn đồng bộ).
> 6. **Phạm vi Table Editor:** Đề xuất bản v1 gồm Columns / Indexes / Foreign Keys / Triggers / Options; **chưa làm Partitioning** (đưa vào backlog). Đồng ý không?

## 4. Kiến trúc

### 4.1. Sơ đồ thành phần

```mermaid
flowchart TB
  subgraph UI["UI - Svelte 5 + TS (WebView)"]
    Shell["App Shell / Layout / Theme / i18n"]
    Conn["Connection Manager"]
    Nav["Schema Navigator"]
    Ed["SQL Editor (CodeMirror 6)"]
    Grid["Result Grid (virtualized)"]
    Out["Output Panel"]
    Tools["Import/Export, Users, Explain, Diagram, Transfer"]
  end
  subgraph Tauri["src-tauri (app crate)"]
    Cmd["Commands (IPC)"]
    Ev["Events / Channels (progress, rows)"]
    State["AppState: SessionManager, TaskManager, ResultStore"]
  end
  subgraph Crates["Rust workspace crates"]
    Core["qf-core: types, errors, task/progress, settings"]
    Store["qf-store: SQLite, keyring, vault"]
    Sql["qf-sql: lexer, splitter, classifier, transforms"]
    Db["qf-db: mysql_async, SSH tunnel, metadata, exec, cancel, explain"]
    Xfer["qf-transfer: import/export, schema transfer, diff"]
  end
  UI <-->|invoke / Channel| Tauri
  Tauri --> Core & Store & Sql & Db & Xfer
  Xfer --> Db & Sql
  Db --> Sql & Core
  Store --> Core
  Db -->|TCP / TLS / SSH| MySQL[("MySQL 8.0 / 8.4")]
```

### 4.2. Mô hình connection runtime (đảm bảo an toàn mục 5.4, 6.5)

```mermaid
flowchart LR
  S["Session (1 saved connection đang mở)"] --> T["SSH tunnel (dùng chung trong session, nếu có)"]
  S --> C0["Control conn: metadata, KILL QUERY, COUNT(*)"]
  S --> C1["Editor tab 1 conn"]
  S --> C2["Editor tab 2 conn"]
  S --> J["Job conn (mỗi import/export/transfer 1 conn riêng)"]
```

- Mỗi **tab editor có connection riêng** → tab này chạy query không chặn tab khác; transaction của mỗi tab độc lập.
- **Control connection** chỉ dùng cho metadata & `KILL QUERY <id>` → nút dừng vẫn hoạt động khi tab đang bận.
- **Job connection** riêng cho mỗi import/export → không đụng transaction của tab editor. Mọi `SET` chỉ ở mức **SESSION**, không bao giờ `GLOBAL`, không `FLUSH TABLES WITH READ LOCK`.
- Default schema (`USE`) được áp dụng cho mọi connection của session (cả connection tạo sau).

### 4.3. Luồng dữ liệu kết quả (tối ưu dữ liệu lớn)

```mermaid
sequenceDiagram
  participant UI
  participant Cmd as Tauri Command
  participant Exec as qf-db Executor
  participant RS as ResultStore (Rust)
  UI->>Cmd: execute(tab_id, sql, options)
  Cmd->>Exec: split -> classify -> apply limit
  loop mỗi statement
    Exec-->>UI: Channel: StatementStarted / Progress
    Exec->>RS: stream rows (text protocol, compact Vec<Option<Box<str>>>)
    Exec-->>UI: Channel: ResultReady{result_id, columns, row_count}
  end
  UI->>Cmd: get_rows(result_id, offset, count) (chỉ vùng đang hiển thị)
  Cmd-->>UI: rows window
  Cmd->>Cmd: (nền) COUNT(*) trên control conn -> total_rows
```

- Dữ liệu dòng **nằm ở Rust**; UI chỉ lấy *cửa sổ* đang hiển thị → RAM của WebView ổn định.
- Dùng **text protocol** cho query tự do → giá trị hiển thị đúng như server trả về (không lệch timezone/độ chính xác).
- Sort theo column header thực hiện trong Rust (so sánh theo kiểu dữ liệu), UI lấy lại cửa sổ.

### 4.4. Cấu trúc repo dự kiến

```
QueryForge/
├─ Cargo.toml                 # workspace
├─ crates/
│  ├─ qf-core/                # domain types, AppError(code+params), TaskManager, progress, settings model
│  ├─ qf-store/               # SQLite (connections, folders, tabs, settings, layouts), keyring, vault
│  ├─ qf-sql/                 # lexer, splitter (DELIMITER), classifier, LIMIT injection, DEFINER strip, context analyzer
│  ├─ qf-db/                  # mysql_async wrapper, SSH tunnel, session, exec, cancel, metadata, privileges, explain+rules
│  └─ qf-transfer/            # export/import SQL/CSV/JSON, schema diff, schema transfer
├─ src-tauri/                 # commands, events, state, capabilities, tauri.conf.json, icons
├─ ui/                        # Svelte 5 + TS + Vite
│  └─ src/lib/{ipc,stores,components,features/*,i18n,themes,icons,guide}
├─ tests/fixtures/            # docker-compose (mysql80, mysql84, mariadb11, sshd), seed SQL, data generator
├─ packaging/                 # nsis/, linux/(desktop, metainfo), arch/PKGBUILD
├─ docs/                      # plan/, adr/, user-guide/
└─ .github/workflows/         # ci.yml, release.yml
```

> [!NOTE]
> Tách 5 crate có mục đích cụ thể: các crate thuần (`qf-sql`, `qf-core`) test nhanh, không cần IO; `qf-db`/`qf-transfer` được integration-test với MySQL thật. Không tạo thêm tầng trừu tượng "multi-database driver" vì phạm vi chỉ có MySQL (mục 13.2: tránh abstraction không phục vụ mục đích).

## 5. Quy trình phát triển bắt buộc (mục 14) áp dụng cho mọi task

Mỗi task trong các file phase đều tuân theo **Definition of Done (DoD)** sau:

| Bước | Sản phẩm bắt buộc |
|------|------------------|
| **B1** Phân tích | Mục "Phân tích" trong PR/task note: mục tiêu, phạm vi, ràng buộc, edge cases |
| **B2** Chọn phương pháp | Liệt kê ≥2 phương án nếu có lựa chọn không hiển nhiên |
| **B3** Đánh giá | Đánh giá đúng đắn / hiệu năng / bảo mật / bảo trì / **tác động module khác**; quyết định lớn → ghi **ADR** `docs/adr/NNNN-*.md` |
| **B4** Code | Triển khai đúng phương án đã chọn |
| **B5** Review | Tự review checklist: logic, lỗi, bảo mật (không log secret), hiệu năng, ảnh hưởng chéo |
| **B6** Test | Unit + integration (+ E2E khi có UI) theo mục "Kiểm thử" của task |
| **B7/B8** Sửa & test lại | Lặp cho đến khi xanh; chạy **regression suite** của các module bị ảnh hưởng |
| Gate | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `pnpm lint`, `pnpm check`, `pnpm test` đều pass trên CI (Windows + Linux) |

Không task nào được đánh dấu xong khi chưa có kết quả kiểm thử xác nhận (mục 14.3).

## 6. Chỉ tiêu đo lường (chuyển "tuyệt đối" thành tiêu chí kiểm chứng được — mục 16)

> Giá trị dưới đây là **đề xuất**; sẽ đo baseline ở P0 trên máy tham chiếu (ghi rõ cấu hình) và chốt lại.

| Mã | Chỉ tiêu | Ngưỡng đề xuất | Cách đo |
|----|---------|---------------|--------|
| K1 | Kích thước installer Windows | ≤ 20 MB | file size CI artifact |
| K2 | Cold start đến khi tương tác được | ≤ 2.0 s | E2E timer, 10 lần, median |
| K3 | RAM khi idle (Rust process) / tổng cả WebView | ≤ 60 MB / ≤ 300 MB | đo bộ nhớ tiến trình sau 60 s idle |
| K4 | CPU khi idle | ≤ 1 % trung bình | đo trong 60 s |
| K5 | Độ trễ gõ phím trong editor (file 10k dòng) | ≤ 16 ms p95 | performance marks |
| K6 | Autocomplete hiện ra (5k bảng, 100k cột trong metadata) | ≤ 100 ms p95 | benchmark |
| K7 | Fetch 100k dòng × 20 cột (localhost) | ≤ 3 s, UI không đứng > 100 ms | E2E + long-task observer |
| K8 | Cuộn grid | ≥ 55 fps với 100k dòng | trace FPS |
| K9 | Nhấn Stop → đã gửi `KILL QUERY` / UI về trạng thái rảnh | ≤ 200 ms / ≤ 1 s | integration test `SELECT SLEEP(60)` |
| K10 | Export SQL toàn schema | thời gian ≤ 1.5× `mysqldump --single-transaction` | benchmark dataset 1 GB |
| K11 | Import SQL | thời gian ≤ 1.5× client `mysql < file` | cùng dataset |
| K12 | Kết nối ra ngoài không mong muốn | **0** kết nối ngoài host DB/SSH do người dùng cấu hình | chụp lưu lượng mạng khi chạy E2E (P13) |
| K13 | Secret dạng plaintext trong file cấu hình/log | **0** | test quét file sau E2E |

## 7. Roadmap & Milestones

```mermaid
flowchart LR
  P0["P0 Nền tảng & spike"] --> P1["P1 Core backend"] --> P2["P2 UI Shell & Design System"] --> P3["P3 Connections"]
  P3 --> P4["P4 Schema Navigator"] --> P5["P5 SQL Editor"] --> P6["P6 Result Grid & Output"]
  P6 --> P7["P7 Stored Procedure params"]
  P6 --> P8["P8 Import/Export"]
  P4 --> P9["P9 Users & Privileges"]
  P6 --> P10["P10 Explain & SQL Guide"]
  P4 --> P11["P11 Diagram"]
  P8 --> P12["P12 Schema Transfer"]
  P7 & P8 & P9 & P10 & P11 & P12 --> P13["P13 Hardening"] --> P14["P14 Packaging & Release"]
```

| Phase | Nội dung | Ước lượng | Milestone |
|-------|---------|----------|-----------|
| P0 | Khởi tạo repo, ADR, spike kỹ thuật, CI, test fixtures | 6 d | |
| P1 | Core backend: error model, SQLite, secrets, logging, TaskManager, IPC | 8 d | |
| P2 | UI Shell, design system, theme/skin/font, i18n, icon, background, Settings | 11 d | **M1 — Bộ khung chạy được trên Win/Linux** |
| P3 | Quản lý kết nối: CRUD, folder, TCP/SSH/TLS, test & chẩn đoán lỗi | 11 d | |
| P4 | Schema Navigator, context menu, default schema, inspector, Table/View/Routine editor | 16 d | |
| P5 | SQL Editor: tab, thực thi, phím tắt, format, autocomplete, giới hạn dòng, stop, khôi phục phiên | 15 d | |
| P6 | Result Grid, phân trang/total, sort, cell menu, sửa & apply, Output panel | 13 d | **M2 — MVP SQL client dùng được hằng ngày** |
| P7 | Thực thi Stored Procedure/Function với popup parameter | 4 d | |
| P8 | Import/Export SQL/CSV/JSON | 14 d | |
| P9 | Users & Privileges | 8 d | **M3 — Đầy đủ chức năng quản trị** |
| P10 | Phân tích hiệu năng query + SQL Guide theo ngữ cảnh | 12 d | |
| P11 | Database Diagram | 7 d | |
| P12 | Schema Transfer Wizard | 9 d | **M4 — Đủ tính năng** |
| P13 | Hardening: hiệu năng, bảo mật, a11y, regression, tài liệu người dùng | 10 d | |
| P14 | Đóng gói & phát hành, kiểm thử cài đặt trên 7 OS | 7 d | **M5 — Release 1.0** |
| | **Tổng** | **≈ 151 ngày công** (+15–20 % dự phòng ⇒ ~175–180 d) | |

## 8. Danh mục file kế hoạch chi tiết

| File | Phase |
|------|-------|
| [progress_tracker.md](./PROGRESS.md) | Quản lý tiến trình 138 tasks (P0–P14) + câu lệnh Resume |
| [phase_00_01_foundation_core.md](./phase_00_01_foundation_core.md) | P0, P1 |
| [phase_02_ui_shell.md](./phase_02_ui_shell.md) | P2 |
| [phase_03_connections.md](./phase_03_connections.md) | P3 |
| [phase_04_schema.md](./phase_04_schema.md) | P4 |
| [phase_05_sql_editor.md](./phase_05_sql_editor.md) | P5 |
| [phase_06_07_results_output_routines.md](./phase_06_07_results_output_routines.md) | P6, P7 |
| [phase_08_import_export.md](./phase_08_import_export.md) | P8 |
| [phase_09_users_privileges.md](./phase_09_users_privileges.md) | P9 |
| [phase_10_analysis_guide.md](./phase_10_analysis_guide.md) | P10 |
| [phase_11_12_diagram_transfer.md](./phase_11_12_diagram_transfer.md) | P11, P12 |
| [phase_13_14_hardening_release.md](./phase_13_14_hardening_release.md) | P13, P14 |

**Quy ước task:** `P<phase>-T<số>`; mỗi task có *Mục tiêu · Phụ thuộc · Thực hiện (các bước) · File/Module · Tiêu chí chấp nhận · Kiểm thử · Ước lượng*.

## 9. Ma trận truy vết yêu cầu → task

| Mục yêu cầu | Task chính |
|------------|-----------|
| 1.2 Rust, 1.3 OS mục tiêu | P0-T01..T03, P14-T01..T08 |
| 2 Giao diện: theme/font/cỡ chữ/skin | P2-T02..T06 |
| 2 Icon app, bộ icon, background | P2-T07..T09 |
| 2 Ngôn ngữ EN (mặc định)/VI | P2-T10, P13-T07 |
| 3.1 Danh sách kết nối, folder, CRUD | P3-T01..T03, P3-T09..T10 |
| 3.2 TCP/IP, TCP/IP over SSH | P3-T04..T06, P3-T11 |
| 3.3 Test Connection, Save, giải thích lỗi | P3-T07..T08, P3-T12 |
| 3.4 Quản lý user/quyền | P9-T01..T08 |
| 4.1–4.3 Schema, nhóm đối tượng, context menu, thuộc tính | P4-T01..T07 |
| 4.2 Set as Default Schema | P4-T05 |
| 4.4 Table: tạo mới, hover hiển thị cột, thao tác | P4-T06, P4-T08..T10 |
| 4.5 Schema Transfer Wizard | P12-T01..T07 |
| 5.1–5.3 Phạm vi, định dạng, tùy chọn export | P8-T01..T08 |
| 5.4 An toàn import/export, % tiến trình | P8-T02, P8-T09..T10, P13-T03 |
| 6.1 Editor, chạy 1/nhiều câu, format, gợi ý | P5-T01..T05, P5-T08..T09 |
| 6.2 Phím tắt Ctrl+F5/S/D | P5-T06..T07 |
| 6.3 Lưu/khôi phục phiên | P5-T12 |
| 6.4 Giới hạn số dòng theo connection | P5-T10 |
| 6.5 Dừng truy vấn an toàn | P5-T11 |
| 7.1–7.3 Result grid, số thứ tự, type, sort, cell menu, phân trang/total | P6-T01..T09 |
| 8 Output panel (pin) | P6-T10 |
| 9.1 Đánh giá hiệu năng query | P10-T01..T05 |
| 9.2 Hướng dẫn cấu trúc SQL theo ngữ cảnh | P10-T06..T09 |
| 10 Popup parameter của SP | P7-T01..T04 |
| 11 Diagram một/nhiều schema | P11-T01..T06 |
| 12 Progress %, trạng thái, lỗi | P1-T06, P3-T08, P5-T09, P8-T09 |
| 13.1 Bảo mật/offline | P1-T03..T04, P2-T01, P13-T04..T05 |
| 13.2 Hiệu năng | Chỉ tiêu mục 6, P13-T01..T02 |
| 13.3, 14 Chất lượng & quy trình | Mục 5 (DoD), P0-T04, P13-T06 |
| 16 Nghiệm thu | P13, P14-T09 |

## 10. Rủi ro chính & giảm thiểu

| Rủi ro | Ảnh hưởng | Giảm thiểu |
|-------|----------|-----------|
| `russh`/`mysql_async` thiếu tính năng hoặc có lỗi trong tình huống thực tế (thuật toán host key cũ, plugin xác thực) | Không kết nối được | **Spike P0-T05** kiểm chứng sớm; phương án dự phòng là `ssh2` (libssh2) |
| WebKitGTK trên Linux chậm hơn WebView2 | Grid/editor giật | Virtualization nghiêm ngặt, đo K5/K7/K8 trên Linux ngay từ P2 |
| Keyring không có trên một số Linux (WM tối giản, Arch) | Không lưu được mật khẩu | Fallback vault (D3) + tùy chọn "luôn hỏi mật khẩu" |
| Splitter SQL không đúng trong trường hợp biên (DELIMITER, comment `/*! */`, chuỗi có `;`) | Chạy sai câu | Lexer tự viết + bộ test lớn (property test/fuzz) ở P1/P5 |
| `COUNT(*)` tổng dòng tốn tài nguyên | Ảnh hưởng server | Connection riêng, timeout, có thể tắt (mục 2) |
| Nội dung SQL Guide song ngữ khối lượng lớn | Trễ P10 | Giới hạn chủ đề theo yêu cầu 9.2; review đối chiếu tài liệu MySQL 8.0/8.4 |
| Đóng gói Arch/Fedora khác biệt phụ thuộc WebKitGTK | Lỗi cài đặt | Kiểm thử cài đặt trong container/VM từng distro (P14-T09) |

**Hệ điều hành tối thiểu** (do Tauri 2 cần WebView2 / `webkit2gtk-4.1`): Windows 10 1803+ / 11; Ubuntu 22.04+; Debian 12+; Linux Mint 21+; Zorin OS 17+; Fedora 38+; Arch (rolling).

## 11. Proposed Changes (sau khi duyệt)

Sau khi bạn duyệt, tôi sẽ tạo trong repo:

#### [NEW] `docs/plan/00_master_plan.md` — nội dung file này
#### [NEW] `docs/plan/PROGRESS.md` — file quản lý tiến trình 138 tasks + câu lệnh Resume
#### [NEW] `docs/plan/phase_*.md` — 11 file phase chi tiết
#### [NEW] `docs/adr/0000-template.md` — mẫu ADR (B1–B3)
#### [NEW] `docs/process/definition_of_done.md` — checklist DoD (mục 5)

Code chỉ bắt đầu khi bạn yêu cầu triển khai P0.

## 12. Verification Plan (cho bộ tài liệu này)

- Đối chiếu **ma trận truy vết** (mục 9): mọi gạch đầu dòng của 16 mục yêu cầu đều có ít nhất một task.
- Mỗi task có **tiêu chí chấp nhận đo được** và **cách kiểm thử**.
- Bạn review và trả lời các *Open Questions*; tôi cập nhật kế hoạch trước khi lưu vào `docs/`.
