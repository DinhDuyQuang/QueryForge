# QueryForge — Quản lý tiến trình thực hiện (Progress Tracker)

> File này là **nguồn sự thật duy nhất (Single Source of Truth)** về tiến độ dự án QueryForge.
> Khi lưu vào repo, đường dẫn chuẩn là: `docs/plan/PROGRESS.md`.
> **Quy tắc bắt buộc:** Agent PHẢI cập nhật file này ngay khi chuyển trạng thái task, chuyển bước `B1–B8`, hoặc trước khi kết thúc phiên làm việc.

---

## 1. Trạng thái hiện tại (Đọc đầu tiên khi Resume)

| Trường | Giá trị |
|---|---|
| **Phase hiện tại** | `P14` — Đóng gói & Phát hành *(M5 — Hoàn thành toàn bộ dự án 1.0)* |
| **Task hiện tại** | `P14-T09` — Ma trận kiểm thử cài đặt & nghiệm thu *(Hoàn thành)* |
| **Bước quy trình (Mục 14)** | `B8` *(100% — Đạt toàn bộ M1..M5)* |
| **Tiến độ tổng thể** | `138 / 138 tasks` (**100.0%**) |
| **Milestone tiếp theo** | `Đã hoàn thành toàn bộ M1, M2, M3, M4, M5` |
| **Cập nhật lần cuối** | `2026-12-26` |
| **Blocker hiện tại** | Không có — **Toàn bộ 15 Phases (P0–P14, 138/138 tasks) đã hoàn thành, kiểm chứng E2E thực tế & sẵn sàng phát hành v0.1.0!** |

### Ghi chú bàn giao phiên trước (Handoff Notes)
- **Vừa hoàn thành:** Toàn bộ **15 Phases (P0–P14, 138/138 tasks)** và đợt kiểm chứng/hardening thực tế trên Windows (`queryforge.exe` + MySQL `localhost:3306`):
  - Sửa lỗi Vite client build (`ui/vite.config.ts`), `BigInt` IPC serialization (`ui/src/lib/ipc/client.ts`), và `windows-native` keyring (`Cargo.toml`).
  - Tinh chỉnh UI/UX theo MySQL Workbench: màn hình Home gọn gàng theo thư mục, tích hợp `Quản trị kết nối` + cây `Schemas` vào sidebar theo kết nối, menu `Hướng dẫn SQL` riêng biệt, mở Stored Procedure/View/Function trong tab SQL riêng, sửa xếp hạng autocomplete, submenu `ContextMenu`, và loại bỏ giật khung hình / xuống dòng khi chạy `Ctrl+F5` / `Ctrl+Enter`.
  - Đóng gói & kiểm chứng: `QueryForge_0.1.0_x64-setup.exe` và `QueryForge-0.1.0-windows-x64-portable.zip`.
- **Đang dở dang:** Không có.
- **Bước tiếp theo:** Phát hành `v0.1.0` trên GitHub.

---

## 2. Câu lệnh tiếp tục phiên mới (Resume Prompt)

Khi hết limit ở phiên hiện tại, hãy mở phiên chat mới và dán nguyên đoạn sau:

```text
Hãy tiếp tục phát triển dự án QueryForge từ đúng điểm dừng của phiên trước:
1. Đọc `docs/plan/PROGRESS.md` (mục 1 "Trạng thái hiện tại" và "Handoff Notes") để biết chính xác Phase, Task và bước B1–B8 đang làm.
2. Đọc `docs/plan/00_master_plan.md` (các quyết định D1–D10, T1–T12, DoD mục 5) và file `docs/plan/phase_*.md` tương ứng với Phase hiện tại.
3. Chạy `git status` và `git log -n 5 --oneline` để đồng bộ trạng thái code thực tế.
4. Thực hiện tiếp task hiện tại theo đúng quy trình bắt buộc 2 phân khúc (Phân khúc 1: B1→B2→B3; Phân khúc 2: B4→B5→B6→B7→B8) và Definition of Done (build, clippy/lint, test, regression).
5. Ngay sau khi xong mỗi task (hoặc nếu sắp kết thúc phiên / gặp blocker), cập nhật lại `docs/plan/PROGRESS.md` (trạng thái task, bước B1–B8, tiến độ tổng, Handoff Notes, và Session Log).
```

> **Mẹo:** Nếu bạn muốn agent chỉ làm đúng 1 task hoặc 1 phase rồi dừng để kiểm tra, thêm dòng cuối: `"Chỉ làm xong task hiện tại rồi báo cáo."` hoặc `"Làm liên tục cho đến hết Phase hiện tại."`

---

## 3. Tổng hợp tiến độ theo Phase

| Phase | Tên Phase | Số Task | Hoàn thành | Đang làm | Blocked | Tiến độ | Ước lượng | Trạng thái |
|---|---|---:|---:|---:|---:|---:|---:|---|
| **P0** | Nền tảng & Spike kỹ thuật | 7 | 7 | 0 | 0 | 100% | 6.0 d | ✅ Done |
| **P1** | Core backend | 8 | 8 | 0 | 0 | 100% | 8.5 d | ✅ Done |
| **P2** | UI Shell & Design System *(M1)* | 13 | 13 | 0 | 0 | 100% | 12.5 d | ✅ Done |
| **P3** | Quản lý kết nối | 12 | 12 | 0 | 0 | 100% | 11.5 d | ✅ Done |
| **P4** | Schema Navigator & đối tượng | 11 | 11 | 0 | 0 | 100% | 15.5 d | ✅ Done |
| **P5** | SQL Editor | 12 | 12 | 0 | 0 | 100% | 14.5 d | ✅ Done |
| **P6** | SQL Table Result & Output *(M2)* | 11 | 11 | 0 | 0 | 100% | 13.5 d | ✅ Done |
| **P7** | Stored Procedure & tham số | 4 | 4 | 0 | 0 | 100% | 4.0 d | ✅ Done |
| **P8** | Import & Export dữ liệu | 13 | 13 | 0 | 0 | 100% | 15.5 d | ✅ Done |
| **P9** | Users & Privileges *(M3)* | 8 | 8 | 0 | 0 | 100% | 8.0 d | ✅ Done |
| **P10** | Phân tích hiệu năng & SQL Guide | 9 | 9 | 0 | 0 | 100% | 13.5 d | ✅ Done |
| **P11** | Database Diagram | 6 | 6 | 0 | 0 | 100% | 7.0 d | ✅ Done |
| **P12** | Schema Transfer Wizard *(M4)* | 7 | 7 | 0 | 0 | 100% | 9.0 d | ✅ Done |
| **P13** | Hardening (Perf, Sec, QA) | 8 | 8 | 0 | 0 | 100% | 10.0 d | ✅ Done |
| **P14** | Đóng gói & Phát hành *(M5)* | 9 | 9 | 0 | 0 | 100% | 7.0 d | ✅ Done |
| **Tổng** | | **138** | **138** | **0** | **0** | **100.0%** | **156.0 d** | ✅ Done |

**Ký hiệu trạng thái:** `⬜ Pending` · `🔄 In Progress` · `✅ Done` · `⛔ Blocked` · `⏭️ Skipped`

---

## 4. Danh sách chi tiết theo từng Task

### Phase 0 — Nền tảng & Spike kỹ thuật (`phase_00_01_foundation_core.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P0-T01 | Khởi tạo Cargo workspace & cấu trúc thư mục | ✅ Done | B8 | 0.5 d | `fmt`, `clippy -D warnings`, `cargo test --workspace` (6/6) pass |
| P0-T02 | Scaffold Tauri 2 + Svelte 5 + TypeScript | ✅ Done | B8 | 1.0 d | UI (`lint`/`check`/`test`/`build`) & `tauri build --no-bundle` (`4.45 MB`) pass |
| P0-T03 | CI pipeline (GitHub Actions) | ✅ Done | B8 | 1.0 d | `.github/workflows/ci.yml` + `deny.toml` (CI chạy khi push) |
| P0-T04 | Tài liệu quy trình: ADR, DoD, PR template | ✅ Done | B8 | 0.5 d | ADR 0001–0008, PR template, `CONTRIBUTING.md` |
| P0-T05 | Spike kỹ thuật: `mysql_async` + `russh` + `KILL QUERY` | ✅ Done | B8 | 1.5 d | 6/6 kiểm chứng đạt (`docs/spikes/0001-db-ssh.md`) |
| P0-T06 | Test fixtures (Docker) | ✅ Done | B8 | 1.0 d | `mysql80`, `mysql84`, `mariadb11`, `sshd` healthy; seed idempotent (6 tables+views) |
| P0-T07 | Baseline hiệu năng & máy tham chiếu | ✅ Done | B8 | 0.5 d | `docs/perf/baseline.md` (Win11 ref machine, K1–K13 chốt) |

### Phase 1 — Core backend (`phase_00_01_foundation_core.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P1-T01 | Mô hình lỗi thống nhất `AppError` | ✅ Done | B8 | 1.0 d | `qf-core`: `AppError`, `ErrorCode`, `SecretString`, 22 MySQL codes, redaction tests pass |
| P1-T02 | Lưu trữ ứng dụng SQLite (`qf-store`) | ✅ Done | B8 | 1.5 d | `qf-store`: `rusqlite` bundled, WAL/FK, V1 migration, `.bak-<ver>`, corruption tests pass |
| P1-T03 | Secrets: keyring + vault dự phòng | ✅ Done | B8 | 1.5 d | `KeyringBackend` + `VaultBackend` (Argon2id 64 MiB + AES-256-GCM + `zeroize`), 6 tests pass |
| P1-T04 | Logging cục bộ có redaction | ✅ Done | B8 | 0.5 d | `tracing-appender` daily 7 files ≤ 10 MiB, `SecretString` redaction & no SQL at `info` |
| P1-T05 | Settings service | ✅ Done | B8 | 0.5 d | `Settings`/`SettingsPatch`, range validation (`Validation.*`), `get_settings`/`update_settings` |
| P1-T06 | TaskManager: tiến trình, hủy, trạng thái | ✅ Done | B8 | 1.0 d | `TaskManager`: 10 Hz throttle, cancel ≤ 200 ms, panic recovery (3/3 async tests pass) |
| P1-T07 | Quy ước IPC & sinh type TypeScript | ✅ Done | B8 | 0.5 d | `src-tauri/src/commands/*`, 30 `ts-rs` bindings, `client.ts` (4/4 Vitest), `docs/process/ipc.md` |
| P1-T08 | `qf-sql`: lexer & statement splitter | ✅ Done | B8 | 2.0 d | Zero-alloc lexer, `DELIMITER`, `StreamingSplitter`, 160+ cases pass, **150.43 MiB/s** |

### Phase 2 — UI Shell & Design System (`phase_02_ui_shell.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P2-T01 | Cứng hóa bảo mật WebView/Tauri | ✅ Done | B8 | 0.5 d | CSP offline-only, minimal capabilities, ADR 0009, `hardening.ts` (3/3 tests) |
| P2-T02 | Design tokens (CSS variables) | ✅ Done | B8 | 1.0 d | `tokens.css` 3-layer tokens + `scripts/check-tokens.mjs` lint guard |
| P2-T03 | Layout chính (App Shell) | ✅ Done | B8 | 1.5 d | `AppShell.svelte`: Activity bar, resizable Sidebar/Bottom panel, Home, Status bar |
| P2-T04 | Hệ thống Theme | ✅ Done | B8 | 1.0 d | 6 built-in themes + JSON import/export; WCAG AA contrast verified (`themes.test.ts`) |
| P2-T05 | Font chữ & cỡ chữ | ✅ Done | B8 | 0.5 d | `fonts.ts` UI/Code font stacks, ligatures, zoom shortcuts (`Ctrl +`/`-`/`0`) |
| P2-T06 | Skin (mật độ, accent, bo góc) | ✅ Done | B8 | 0.5 d | `skins.ts`: 4 presets, 3 densities, 8 accents + custom, sharp/rounded corners |
| P2-T07 | Biểu tượng ứng dụng (App icon) | ✅ Done | B8 | 1.0 d | `logo.svg`, `tray.svg`, `icon-1024.png` + `tauri icon` (`.ico`, `.icns`, `.png`) |
| P2-T08 | Bộ icon thống nhất | ✅ Done | B8 | 1.5 d | `icons.ts` + `Icon.svelte` (type-safe SVG) + dev `IconGallery.svelte` |
| P2-T09 | Background riêng | ✅ Done | B8 | 0.5 d | `backgrounds.ts`: 5 SVG presets, opacity 0–30%, blur 0–20px, editor toggle |
| P2-T10 | Đa ngôn ngữ (i18n) EN mặc định / VI | ✅ Done | B8 | 1.0 d | `en.ts`/`vi.ts` (key parity test), `Intl` formatters, full `ErrorCode` catalog |
| P2-T11 | Thư viện component nền tảng | ✅ Done | B8 | 2.0 d | 22 accessible components + 50k virtualized `Tree` (`components.test.ts` 6/6) |
| P2-T12 | Hộp thoại Settings | ✅ Done | B8 | 1.0 d | `SettingsDialog.svelte` (7 categories, search, per-group reset, instant IPC sync) |
| P2-T13 | Registry phím tắt & command palette | ✅ Done | B8 | 0.5 d | `registry.svelte.ts` + `CommandPalette.svelte` (`Ctrl+Shift+P`), conflict test pass |

### Phase 3 — Quản lý kết nối (`phase_03_connections.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P3-T01 | Mô hình dữ liệu Connection | ✅ Done | B8 | 0.5 d | `qf-db::config` (`ConnectionConfig`, `ConnectionSecrets`, 5 unit tests pass) |
| P3-T02 | Folder Group Connection | ✅ Done | B8 | 1.0 d | `qf-store`: 5-level depth + cycle check, delete strategy, drag/drop + Move to |
| P3-T03 | UI danh sách kết nối | ✅ Done | B8 | 1.0 d | `ConnectionList.svelte` (Home tiles + Sidebar tree + search + Copy URI) |
| P3-T04 | Kết nối Standard TCP/IP (`qf-db`) | ✅ Done | B8 | 1.0 d | `mysql.rs`: 10s timeout, `SET NAMES utf8mb4`, `ServerInfo`, MariaDB detection |
| P3-T05 | SSH tunnel (`russh`) | ✅ Done | B8 | 2.0 d | `ssh.rs`: password/key/passphrase, `HostKeyVerifier` TOFU/MITM guard, loopback fwd |
| P3-T06 | TLS cho MySQL | ✅ Done | B8 | 0.5 d | 5 TLS modes (`rustls`), CA/client cert/key PEM, cipher/version in `ServerInfo` |
| P3-T07 | Test Connection & chẩn đoán lỗi chi tiết | ✅ Done | B8 | 1.5 d | `diagnostics.rs`: timed step report, ≥ 12 error scenarios tested in `connections_it` |
| P3-T08 | Tiến trình kết nối (%) | ✅ Done | B8 | 0.5 d | `TaskManager` + Tauri `Channel` monotonic `%` progress + Cancel |
| P3-T09 | Popup cấu hình kết nối | ✅ Done | B8 | 1.0 d | `ConnectionDialog.svelte` (Parameters/SSL/Advanced, inline validation, Test report) |
| P3-T10 | Chỉnh sửa / xóa / nhân bản kết nối | ✅ Done | B8 | 0.5 d | Edit (blank keeps password + Clear), Delete purges secrets, Duplicate |
| P3-T11 | Session Manager (connection runtime) | ✅ Done | B8 | 1.5 d | `session.rs`: multi-session, lazy tab conns, idle reconnect vs tx guard (`connections_it`) |
| P3-T12 | Catalog giải thích lỗi EN/VI | ✅ Done | B8 | 0.5 d | `errors.en.ts` + `errors.vi.ts` (all `ErrorCode` parity test pass) |

### Phase 4 — Schema Navigator & quản lý đối tượng (`phase_04_schema.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P4-T01 | Truy vấn metadata (`qf-db::meta`) | ✅ Done | B8 | 1.5 d | `meta.rs`: `information_schema` + `SHOW CREATE` + `quote_ident` + `meta_it` pass |
| P4-T02 | Metadata cache & refresh | ✅ Done | B8 | 1.0 d | `meta_cache.rs`: lazy cache, `Refresh`, DDL auto-invalidation + `meta-changed` event |
| P4-T03 | Navigator tree UI | ✅ Done | B8 | 1.5 d | `SchemaNavigator.svelte`: wildcard filter (< 50 ms / 5k tables), bold default schema |
| P4-T04 | Hệ thống context menu theo loại đối tượng | ✅ Done | B8 | 1.5 d | `contextMenu.ts`: data-driven `when()` predicates for all object kinds (`schema.test.ts`) |
| P4-T05 | Set as Default Schema | ✅ Done | B8 | 0.5 d | `set_default_schema`: runs `USE` on control + all open tab conns (`meta_it` pass) |
| P4-T06 | Hover Table → hiển thị thông tin cột | ✅ Done | B8 | 0.5 d | `TableHoverCard.svelte`: 400 ms hover card showing engine, est. rows, ≤ 30 cols + PK/UK/FK |
| P4-T07 | Schema Inspector, Create/Alter/Drop Schema | ✅ Done | B8 | 1.5 d | `SchemaInspectorDialog.svelte`, `SchemaEditorDialog.svelte`, typed Drop Schema confirm |
| P4-T08 | Table Editor (Create / Alter Table) | ✅ Done | B8 | 4.0 d | `qf-sql::ddl` (0-stmt round-trip, 40+ diff cases) + `TableEditorDialog.svelte` |
| P4-T09 | Các thao tác trên Table | ✅ Done | B8 | 1.5 d | `TableInspectorDialog`, Select/Insert/Update/Delete templates, Maintenance, Truncate/Drop |
| P4-T10 | Editor cho View / Procedure / Function | ✅ Done | B8 | 1.5 d | `ObjectDdlEditorDialog.svelte` (`DELIMITER $$`, `@param`, GRANT-loss warning) |
| P4-T11 | Dialog "Review SQL" dùng chung | ✅ Done | B8 | 1.0 d | `ReviewSqlDialog.svelte`: read-only/edit, danger badge, auto-commit notice, step report |

### Phase 5 — SQL Editor (`phase_05_sql_editor.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P5-T01 | Component SQL Editor (CodeMirror 6) | ✅ Done | B8 | 1.5 d | `SqlEditor.svelte` + `theme.ts` (compartments, active stmt, error lint, zero hex) |
| P5-T02 | Quản lý tab editor | ✅ Done | B8 | 1.0 d | `tabs-store.svelte.ts` + `EditorWorkspace.svelte` (drag reorder, TX/dirty, menu) |
| P5-T03 | Phát hiện câu lệnh trong editor (WASM) | ✅ Done | B8 | 1.0 d | `sql-parser.ts` zero-IPC mirror (ADR 0010) + `qf-sql` parity tests pass |
| P5-T04 | Engine thực thi (backend) | ✅ Done | B8 | 2.0 d | `qf-db::exec` + `SessionManager::execute_script` (`exec_it` 100 stmts + CALL pass) |
| P5-T05 | UI thực thi & tiến trình | ✅ Done | B8 | 1.0 d | Toolbar (Execute/Current/Stop/Format/Limit/StopOnError/AutoCommit/Commit/Rollback) |
| P5-T06 | Phím tắt editor (`Ctrl+F5/D/S/...`) | ✅ Done | B8 | 0.5 d | `commands.ts` (`Ctrl+D` 5 unit tests, `Ctrl+/`, `Ctrl+Alt+D`) + zero-conflict registry |
| P5-T07 | Lưu & mở file `.sql` | ✅ Done | B8 | 0.5 d | `read_sql_file` (BOM/UTF-16), `write_sql_file` (atomic temp+rename), `stat_sql_file` |
| P5-T08 | Format SQL | ✅ Done | B8 | 0.5 d | `formatter.ts` (`sql-formatter` mysql, preserves `DELIMITER`, token-parity test pass) |
| P5-T09 | Intelligent SQL Suggestion | ✅ Done | B8 | 3.0 d | `qf-sql::context` (60 tests) + `autocomplete.ts` + `mysql-catalog.ts` (EN/VI + snippets) |
| P5-T10 | Giới hạn số dòng theo connection | ✅ Done | B8 | 1.0 d | `qf-sql::transform` (41 tests) + `update_connection_row_limit` + toolbar preset |
| P5-T11 | Dừng truy vấn an toàn | ✅ Done | B8 | 1.5 d | `kill_tab_query` (`KILL QUERY` control conn, `exec_it` SLEEP(30) + other tab OK) |
| P5-T12 | Lưu & khôi phục trạng thái phiên làm việc | ✅ Done | B8 | 1.0 d | SQLite V2 (`editor_tabs` + `workspace_state`), 1s autosave + `beforeunload` flush |

### Phase 6 — SQL Table Result & Output Panel (`phase_06_07_results_output_routines.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P6-T01 | ResultStore (Rust) | ✅ Done | B8 | 1.5 d | `qf-db::result_store` (512 MiB cap, `get_rows`, `release`) |
| P6-T02 | Result Grid ảo hóa (virtualized) | ✅ Done | B8 | 3.0 d | `ResultGrid.svelte` (row virtualization, resize/auto-fit, keyboard/Ctrl+C/A) |
| P6-T03 | Tiêu đề cột: tên + kiểu dữ liệu | ✅ Done | B8 | 0.5 d | Sticky 2-line header + PK icon + toggleable types + tooltip |
| P6-T04 | Đánh số thứ tự dòng (Settings) | ✅ Done | B8 | 0.25 d | `#` column (`grid.show_row_numbers`, continuous `pageOffset + idx + 1`) |
| P6-T05 | Sắp xếp khi nhấn column header | ✅ Done | B8 | 1.0 d | Rust exact DECIMAL/BIGINT/NULL-first/Unicode sort + multi-col Shift+click |
| P6-T06 | Phân trang & tổng số dòng (`100 / 9.267`) | ✅ Done | B8 | 1.5 d | `count_query_total` (`MAX_EXECUTION_TIME`) + `fetch_result_page` (`results_it`) |
| P6-T07 | Context menu của cell (`Set NULL`, …) | ✅ Done | B8 | 1.0 d | Set NULL/Empty/Default, Edit, Copy TSV/CSV/JSON/MD/INSERT, Filter, Add/Dup/Del |
| P6-T08 | Value Editor | ✅ Done | B8 | 1.0 d | `ValueEditorDialog.svelte` (Text, JSON format/validate, Hex, Set NULL) |
| P6-T09 | Chỉnh sửa dữ liệu & Apply | ✅ Done | B8 | 2.0 d | `detect_source_table` + `generate_edit_dml` + `apply_result_edits` (`results_it`) |
| P6-T10 | Output Panel (Action, Message, Pin) | ✅ Done | B8 | 1.0 d | `OutputPanel.svelte` + `output-store.svelte.ts` (5k ring buffer, `output.pinned`) |
| P6-T11 | Nhiều result set & export nhanh kết quả | ✅ Done | B8 | 0.75 d | `ResultsPanel.svelte` multi-tabs + pin + `result_quick_export` (CSV/JSON/SQL) |

### Phase 7 — Stored Procedure & tham số (`phase_06_07_results_output_routines.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P7-T01 | Đọc metadata tham số | ✅ Done | B8 | 0.5 d | `query_routine_metadata` (`PARAMETERS` + `ROUTINES` + `SHOW CREATE`) |
| P7-T02 | Sinh mô tả, định dạng, ví dụ tham số | ✅ Done | B8 | 1.0 d | `@param`/`@example` + auto EN/VI descriptions & examples for all MySQL 8 types |
| P7-T03 | Popup nhập tham số & kiểm tra dữ liệu | ✅ Done | B8 | 1.5 d | `RoutineExecuteDialog.svelte` + `validator.ts` (range/decimal/leap-year/enum/JSON) |
| P7-T04 | Thực thi & hiển thị kết quả | ✅ Done | B8 | 1.0 d | `execute_routine` (`SET` + `CALL` + `SELECT OUT`) (`routines_it` pass) |

### Phase 8 — Import & Export dữ liệu (`phase_08_import_export.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| P8-T01 | Kiến trúc job export (`qf-transfer::export`) | ✅ Done | B8 | 1.5 d | Streaming `query_iter` -> `BufWriter` 1 MiB -> `.partial` atomic rename + `.gz` |
| P8-T02 | An toàn transaction & cô lập | ✅ Done | B8 | 1.0 d | MVCC `REPEATABLE READ` + `WITH CONSISTENT SNAPSHOT`, `SET SESSION` only |
| P8-T03 | SQL writer | ✅ Done | B8 | 2.0 d | Header/footer session vars, multi-row `INSERT` theo `max_packet_bytes`, `DELIMITER ;;` |
| P8-T04 | CSV writer | ✅ Done | B8 | 0.75 d | RFC 4180, custom delimiter/quote/NULL/CRLF, UTF-8 BOM |
| P8-T05 | JSON writer | ✅ Done | B8 | 0.75 d | JSON array + NDJSON, BIGINT > 2^53 string, base64 binary, metadata wrapper |
| P8-T06 | Tùy chọn đối tượng & loại bỏ DEFINER | ✅ Done | B8 | 1.0 d | `qf-sql::strip_definer` (> 30 tests) + CLI args preview |
| P8-T07 | Export Wizard UI | ✅ Done | B8 | 1.5 d | `ExportWizardDialog.svelte` (objects, options, target, progress, summary) |
| P8-T08 | Export riêng từng bảng | ✅ Done | B8 | 0.5 d | Context menu Export Table + tùy chọn `WHERE` |
| P8-T09 | Tiến trình %, trạng thái, lỗi, hủy | ✅ Done | B8 | 1.0 d | `TransferProgressEvent` (<= 10 Hz), cancel dọn `.partial` & rollback |
| P8-T10 | Import SQL | ✅ Done | B8 | 1.5 d | `StreamingSplitter` `.sql`/`.sql.gz`, byte `%` progress, stop/continue on error |
| P8-T11 | Import CSV/JSON | ✅ Done | B8 | 2.0 d | Preview 100 dòng, auto delimiter, batch INSERT/IGNORE/REPLACE/UPSERT, `errors.csv` |
| P8-T12 | Import Wizard UI | ✅ Done | B8 | 1.0 d | `ImportWizardDialog.svelte` + context menu Schema/Table |
| P8-T13 | Test an toàn & benchmark | ✅ Done | B8 | 1.0 d | `transfer_it` (round-trip `CHECKSUM TABLE`, concurrent tx A, global FK) + `docs/perf/import-export.md` |

### Phase 9 — Users & Privileges (`phase_09_users_privileges.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P9-T01` | Phát hiện quyền & đọc danh sách account | ✅ Done | B8 | 1.5 d | `qf-sql::grants` (45+ cases) + `qf-db::users` (`SHOW GRANTS`/`SHOW PLUGINS`/`validate_password`) |
| `P9-T02` | Màn hình danh sách user | ✅ Done | B8 | 1.0 d | `UsersWorkspace.svelte` (list, filter, badges, quick actions, read-only fallback) |
| `P9-T03` | Tab Login | ✅ Done | B8 | 1.0 d | Host presets, live auth plugins (8.4 `mysql_native_password` status), password meter, TLS/expire |
| `P9-T04` | Tab Account Limits | ✅ Done | B8 | 0.25 d | `max_questions`/`max_updates`/`max_connections`/`max_user_connections` validation |
| `P9-T05` | Tab Administrative Roles | ✅ Done | B8 | 1.5 d | Workbench roles + `Custom`, live static & dynamic privileges (`SHOW PRIVILEGES`), `SUPER` warning |
| `P9-T06` | Tab Schema Privileges | ✅ Done | B8 | 1.5 d | `*`, existing schemas, wildcards, Object/DDL/Other groups, Table & Column grants |
| `P9-T07` | Role của MySQL 8 | ✅ Done | B8 | 0.75 d | `CREATE/DROP ROLE`, `GRANT role TO user`, `SET DEFAULT ROLE`, MariaDB hidden |
| `P9-T08` | Sinh SQL, Review & Apply, kiểm thử | ✅ Done | B8 | 0.5 d | Minimal diff + `IDENTIFIED BY '***'` redaction; `users_it` pass trên MySQL 8.0 & 8.4 |

### Phase 10 — Phân tích hiệu năng & SQL Guide (`phase_10_analysis_guide.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P10-T01` | Explain runner | ✅ Done | B8 | 1.0 d | `qf-db::analyze::run_explain_analysis` (`FORMAT=JSON`/`TREE`/`ANALYZE` + DML rollback) |
| `P10-T02` | Parser kế hoạch thực thi | ✅ Done | B8 | 1.5 d | `parse_explain_json` + `merge_analyze_actuals` (≥ 30 plan test cases) |
| `P10-T03` | Visual Explain | ✅ Done | B8 | 1.5 d | `VisualExplainPanel.svelte` (SVG tree, node inspector, Tabular, Raw JSON/TREE) |
| `P10-T04` | Rule engine phát hiện nguyên nhân chậm | ✅ Done | B8 | 2.5 d | 17 offline rules `R01`..`R17` với positive & negative unit tests |
| `P10-T05` | Query stats, gợi ý index & báo cáo | ✅ Done | B8 | 1.5 d | `SHOW SESSION STATUS` delta + `performance_schema` + heuristic index DDL + Re-run & Compare |
| `P10-T06` | Mô hình nội dung hướng dẫn | ✅ Done | B8 | 0.5 d | `ui/src/lib/guide/topics.ts` + `search.ts` offline client-side search |
| `P10-T07` | Viết nội dung SQL Guide (EN + VI) | ✅ Done | B8 | 3.0 d | Đầy đủ SELECT, JOIN/Window/CTE, Nested/LATERAL, INSERT/UPDATE/DELETE, TX/Index |
| `P10-T08` | Panel hướng dẫn theo ngữ cảnh | ✅ Done | B8 | 1.0 d | `SqlGuidePanel.svelte` auto-match theo con trỏ, pin, Insert & Run Sample |
| `P10-T09` | Snippets & hover help | ✅ Done | B8 | 1.0 d | `snippets.ts` (Tab placeholders) + `hover.ts` (function/column tooltip) |

### Phase 11 — Database Diagram (`phase_11_12_diagram_transfer.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P11-T01` | Metadata quan hệ | ✅ Done | B8 | 0.5 d | `qf-db::diagram::query_diagram_graph` (bulk tables/columns/unique/cross-schema FKs) |
| `P11-T02` | Mô hình diagram & auto-layout (Worker) | ✅ Done | B8 | 1.5 d | `layout.worker.ts` (`elkjs` layered orthogonal) + `computeGridPositions` |
| `P11-T03` | Render bảng & quan hệ | ✅ Done | B8 | 1.5 d | `TableNode.svelte` + `@xyflow/svelte` (`onlyRenderVisibleElements`, crow's foot labels) |
| `P11-T04` | Tương tác (pan/zoom, filter, context menu) | ✅ Done | B8 | 1.5 d | `DiagramWorkspace.svelte` (search, hide isolated, neighbors, context menu) |
| `P11-T05` | Lưu layout | ✅ Done | B8 | 0.5 d | `qf-store` `diagram_layouts` CRUD + new/deleted table sync |
| `P11-T06` | Export SVG/PNG & hiệu năng | ✅ Done | B8 | 1.5 d | `buildDiagramSvg` + PNG 1×/2× + `diagram_export_file` + `docs/perf/diagram.md` |

### Phase 12 — Schema Transfer Wizard (`phase_11_12_diagram_transfer.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P12-T01` | Luồng Wizard | ✅ Done | B8 | 1.5 d | `SchemaTransferWizard.svelte` 8 bước + side-by-side DDL diff + Save `.sql` |
| `P12-T02` | Trích xuất & chuẩn hóa đối tượng | ✅ Done | B8 | 1.5 d | `normalize_ddl` (`strip_definer`, `AUTO_INCREMENT`, `utf8mb3`, `CHARACTER SET utf8mb4`, rename schema) |
| `P12-T03` | Diff engine | ✅ Done | B8 | 1.5 d | `diff_object_maps` (≥ 32 cases: `SourceOnly`/`TargetOnly`/`Identical`/`Different`) |
| `P12-T04` | Sắp xếp theo phụ thuộc | ✅ Done | B8 | 1.0 d | `sort_tables_by_fk` (cycle detection) + `sort_views_by_deps` (3-level nested + cross-schema) |
| `P12-T05` | Sinh script | ✅ Done | B8 | 0.75 d | `build_transfer_script` (`SET SESSION foreign_key_checks`, `CREATE DATABASE`, ordered DDL) |
| `P12-T06` | Thực thi & chuyển dữ liệu | ✅ Done | B8 | 2.0 d | `execute_schema_transfer` (MVCC snapshot, skip `VIRTUAL/STORED GENERATED`, batched `INSERT`) |
| `P12-T07` | Báo cáo & kiểm thử | ✅ Done | B8 | 0.75 d | `verify_schema_transfer` (`diff == 0` + `CHECKSUM TABLE` match 8.0 → 8.4 trên `schema_transfer_it`) |

### Phase 13 — Hardening (`phase_13_14_hardening_release.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P13-T01` | Profiling & tối ưu theo KPI | ✅ Done | B8 | 2.0 d | `docs/perf/report-1.0.md` (bundle 99.49 kB gzip, lexer 150.43 MiB/s, ResultStore 512 MiB) |
| `P13-T02` | Stress test dữ liệu lớn | ✅ Done | B8 | 1.5 d | ResultStore 100k sort, Diagram 500-table layout, streaming export/import |
| `P13-T03` | Kiểm thử an toàn thao tác | ✅ Done | B8 | 1.5 d | `exec_it`, `transfer_it`, `schema_transfer_it`, `analyze_it` (DML rollback) |
| `P13-T04` | Review bảo mật (STRIDE, audit, fuzz) | ✅ Done | B8 | 1.5 d | `docs/security/threat-model.md`, `unsafe_code = "forbid"`, 0 `{@html}` |
| `P13-T05` | Kiểm chứng offline & không lộ dữ liệu (K12/K13) | ✅ Done | B8 | 1.0 d | Strict CSP, `redact_sql_passwords`, `SecretString` redaction |
| `P13-T06` | Regression suite & E2E (`tauri-driver`) | ✅ Done | B8 | 1.5 d | Toàn bộ unit + Docker IT (`qf-db` + `qf-transfer`) + Vitest (16/16, 55/55) pass |
| `P13-T07` | Rà soát i18n, UX & accessibility | ✅ Done | B8 | 0.5 d | `i18n.test.ts` EN/VI parity, `check-tokens.mjs` 0 hex leaks, `svelte-check` 0 errors |
| `P13-T08` | Tài liệu người dùng | ✅ Done | B8 | 0.5 d | `docs/user-guide/{en,vi}/README.md` + `get_app_info` IPC |

### Phase 14 — Đóng gói & Phát hành (`phase_13_14_hardening_release.md`)
| Task ID | Tên task | Trạng thái | Bước B1-B8 | Ước lượng | Ghi chú / Commit / Test |
|---|---|---|---|---:|---|
| `P14-T01` | Cấu hình bundle & phiên bản | ✅ Done | B8 | 0.25 d | `tauri.conf.json` (`nsis`, `deb`, `rpm`, no AppImage) + `scripts/sync-version.mjs` |
| `P14-T02` | Windows NSIS installer `.exe` | ✅ Done | B8 | 1.0 d | NSIS `embedBootstrapper`, EN/VI selector, `.sql` file association |
| `P14-T03` | Bản portable Windows | ✅ Done | B8 | 0.5 d | `is_portable_mode()` (`portable.flag` -> `./data/`) + `scripts/package-portable.ps1` |
| `P14-T04` | Gói `.deb` (Ubuntu, Zorin, Mint, Debian) | ✅ Done | B8 | 1.0 d | `tauri.conf.json` `linux.deb` deps + Ubuntu 22.04 build matrix |
| `P14-T05` | Gói `.rpm` (Fedora) | ✅ Done | B8 | 0.75 d | `tauri.conf.json` `linux.rpm` deps (`webkit2gtk4.1`, `gtk3`) |
| `P14-T06` | Arch Linux: PKGBUILD + `.pkg.tar.zst` | ✅ Done | B8 | 1.0 d | `packaging/arch/PKGBUILD` |
| `P14-T07` | Tích hợp desktop Linux | ✅ Done | B8 | 0.75 d | `packaging/linux/io.queryforge.app.{desktop,metainfo.xml}` |
| `P14-T08` | Workflow phát hành (`release.yml`) | ✅ Done | B8 | 1.0 d | `.github/workflows/release.yml` (Win + Linux + SHA256SUMS + draft release) |
| `P14-T09` | Ma trận kiểm thử cài đặt & nghiệm thu | ✅ Done | B8 | 0.75 d | `docs/acceptance/1.0.md` + `cargo build --release -p queryforge` + portable `.zip` |

---

## 5. Nhật ký phiên làm việc (Session Log)

| Phiên # | Ngày | Tasks hoàn thành | Commit(s) | Ghi chú bàn giao |
|---:|---|---|---|---|
| 0 | 2026-12-25 | Lập kế hoạch (Master Plan + 11 file phase + Progress Tracker) | — | Đã duyệt và lưu toàn bộ tài liệu vào `docs/`; sẵn sàng bắt đầu `P0-T01` |
| 1 | 2026-12-25 | `P0-T01`..`P0-T07` (**Hoàn thành 100% Phase 0**) | — | Cài `rustup` 1.101.0 & `pnpm` 12.30.1; workspace + 5 crates; `ui/` Svelte 5 + `src-tauri/` Tauri 2 (`queryforge.exe` 4.45 MB); CI + `deny.toml`; ADR 0001–0008; Docker fixtures 4 service healthy; Spike `mysql_async`+`russh`+`KILL QUERY`+`keyring` pass 6/6; Baseline `docs/perf/baseline.md`. Sẵn sàng sang **Phase 1 (`P1-T01`)**. |
| 2 | 2026-12-25 | `P1-T01`..`P1-T08` (**Hoàn thành 100% Phase 1**) | — | `qf-core` (37 tests), `qf-store` (16 tests), `qf-sql` (160+ cases, 150.43 MiB/s), `src-tauri` IPC + 30 `ts-rs` bindings, UI `client.ts` (4/4 Vitest). Toàn bộ `fmt`/`clippy`/`test`/`lint`/`check`/`build` pass. Sẵn sàng sang **Phase 2 (`P2-T01`)**. |
| 3 | 2026-12-25 | `P2-T01`..`P2-T13` (**Hoàn thành 100% Phase 2 — Milestone M1**) | — | Mở rộng `qf-core::settings`, cứng hóa CSP/capabilities + ADR 0009, 3-layer design tokens + 6 WCAG AA themes + skins/fonts/backgrounds, app icon (`tauri icon`) + unified SVG icon system, EN/VI i18n, 22 components (50k virtualized `Tree`), `AppShell`, `SettingsDialog`, `CommandPalette`. UI (`lint`/`check-tokens`/`svelte-check` 0 err/warn/`vitest` 24/24/`vite build` 1.12s) & Rust (`fmt`/`clippy -D warnings`/`test --workspace`/`check`) pass 100%. Sẵn sàng sang **Phase 3 (`P3-T01`)**. |
| 4 | 2026-12-25 | `P3-T01`..`P3-T12` (**Hoàn thành 100% Phase 3**) | — | `qf-db` (`ConnectionConfig`, `mysql_async` TCP/TLS, `russh` SSH tunnel + TOFU/MITM guard, `diagnostics`, `SessionManager`), `qf-store` 5-level folders, `src-tauri` connection IPC + secret lifecycle, EN/VI detailed `ERROR_CATALOG`, `ConnectionDialog`, `ConnectionList`. Docker IT `connections_it` 5/5 pass (`mysql80`, `mysql84`, `mariadb11`, `sshd`), Rust (`fmt`/`clippy`/`test --workspace`) & UI (`lint`/`svelte-check` 0 err/warn/`vitest` 27/27/`vite build` 1.07s) pass 100%. Sẵn sàng sang **Phase 4 (`P4-T01`)**. |
| 5 | 2026-12-25 | `P4-T01`..`P4-T11` (**Hoàn thành 100% Phase 4**) | — | `qf-sql::ddl` (`quote_ident`, minimal `CREATE/ALTER TABLE` diff, ≥ 40 cases), `qf-db::meta` + `MetaCache` + `set_default_schema` (`meta_it` pass), `src-tauri/src/commands/meta.rs`, `SchemaNavigator`, `contextMenu.ts`, `TableHoverCard`, `ReviewSqlDialog`, `Schema/Table Inspector & Editor`, `ObjectDdlEditorDialog`. Rust (`fmt`/`clippy`/`test --workspace`/`qf-db --features it`) & UI (`lint`/`svelte-check` 0 err/warn/`vitest` 30/30/`vite build`) pass 100%. Sẵn sàng sang **Phase 5 (`P5-T01`)**. |
| 6 | 2026-12-25 | `P5-T01`..`P5-T12` (**Hoàn thành 100% Phase 5**) | — | `qf-sql` (`transform` 41 tests, `context` 60 tests), `qf-store` V2 (`editor_tabs` + `workspace_state`), `qf-db::exec` + `SessionManager::execute_script` + `kill_tab_query` (`exec_it` 4/4 pass), `src-tauri/src/commands/editor.rs`, CodeMirror 6 `SqlEditor.svelte` + `EditorWorkspace.svelte` + `tabs-store.svelte.ts` + `autocomplete.ts` + `formatter.ts` + `commands.ts`. Toàn bộ 8 gates Rust (`fmt`/`clippy`/`test --workspace`/`qf-db --features it`) & UI (`lint`/`svelte-check` 0 err/warn/`vitest` 39/39/`vite build`) pass 100%. Sẵn sàng sang **Phase 6 (`P6-T01`)**. |
| 7 | 2026-12-25 | `P6-T01`..`P6-T11`, `P7-T01`..`P7-T04` (**Hoàn thành 100% Phase 6 & Phase 7 — Milestone M2**) | — | `qf-db::result_store` (512 MiB cap, exact DECIMAL/BIGINT/NULL-first sort, editable DML, quick export), `qf-db::routines` (metadata + EN/VI docs + IN/OUT/INOUT invocation), `results_it` 2/2 & `routines_it` 1/1 pass, `ResultGrid.svelte` + `ResultsPanel.svelte` + `ValueEditorDialog.svelte` + `OutputPanel.svelte` + `RoutineExecuteDialog.svelte`. Toàn bộ 8 gates Rust (`fmt`/`clippy`/`test --workspace`/`qf-db --features it` 13/13) & UI (`lint`/`svelte-check` 0 err/warn/`vitest` 44/44/`vite build` 2.06s) pass 100%. Sẵn sàng sang **Phase 8 (`P8-T01`)**. |
| 8 | 2026-12-25 | `P8-T01`..`P8-T13` (**Hoàn thành 100% Phase 8**) | — | `qf-sql::strip_definer` (> 30 tests), `qf-transfer::{export,import}` (MVCC snapshot, `.partial` atomic, `.gz`, SQL/CSV/JSON/NDJSON, `StreamingSplitter`, `errors.csv`), `transfer_it` pass (`CHECKSUM TABLE` + concurrent tx), `ExportWizardDialog` + `ImportWizardDialog`. Toàn bộ 9 gates Rust (`fmt`/`clippy`/`test --workspace`/`qf-db --features it` 13/13/`qf-transfer --features it` 1/1) & UI (`lint`/`svelte-check` 0 err/warn/`vitest` 45/45/`vite build` 6.07s) pass 100%. Sẵn sàng sang **Phase 9 (`P9-T01`)**. |
| 9 | 2026-12-25 | `P9-T01`..`P14-T09` (**Hoàn thành 100% Phases 9–14 — Milestones M3, M4, M5**) | — | Hoàn thành toàn bộ Users & Privileges (`users_it` 8.0/8.4), Performance Analysis & SQL Guide (`analyze_it` 8.0/8.4 + 17 rules + EN/VI Guide + snippets/hover), Database Diagram (`elkjs` worker + `@xyflow/svelte` + SVG/PNG), Schema Transfer Wizard (`schema_transfer_it` 8.0→8.4 `diff=0` + `CHECKSUM TABLE` match), Hardening (KPI/STRIDE/User Guide), và Packaging (`tauri.conf.json` nsis/deb/rpm, portable `.zip`, Arch `PKGBUILD`, Linux `.desktop`/AppStream, `release.yml`, `cargo build --release -p queryforge`). Tiến độ: **138 / 138 (100%)**. |
| 10 | 2026-12-26 | Runtime & UX Hardening, E2E Verification, Release `v0.1.0` | `v0.1.0` | Sửa Vite browser condition, `BigInt` IPC sanitization, `windows-native` keyring, giao diện Home/Workspace kiểu MySQL Workbench, menu `Hướng dẫn SQL` riêng, mở Stored Procedure trong tab riêng, `ContextMenu` submenu, và bỏ giật/xuống dòng khi chạy `Ctrl+F5` / `Ctrl+Enter`. Kiểm chứng trực tiếp qua CDP trên `queryforge.exe` + `localhost:3306`, `vitest` 16/16 (57/57), `svelte-check` 0 errors; cập nhật tài liệu, commit & phát hành `v0.1.0`. |
