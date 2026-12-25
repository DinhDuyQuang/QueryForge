# Phase 5 — SQL Editor (≈ 15 d)

**Mục tiêu phase:** đáp ứng mục 6.1–6.5 và tiến trình thực thi query (mục 12).
**Điều kiện hoàn thành:** đạt K5, K6, K9; khôi phục phiên sau khi đóng app (kể cả khi app bị kill) mất tối đa ~1 s nội dung gõ gần nhất.

---

### P5-T01 · Component SQL Editor (CodeMirror 6)
- **Thực hiện:** `SqlEditor.svelte` bọc `EditorView`; extensions: `sql({ dialect: MySQL })`, line numbers, fold, bracket matching, auto-close brackets/quotes, search/replace (`Ctrl+F`/`Ctrl+H`), highlight active line, multi-cursor, theme sinh từ token theme (P2-T04), font/cỡ chữ từ settings; *compartments* để đổi cấu hình runtime không phải tạo lại editor; đánh dấu lỗi (gutter + gạch chân) theo vị trí lỗi trả về từ server; tô nền nhẹ cho câu lệnh tại con trỏ.
- **Tiêu chí chấp nhận:** file 10k dòng — gõ phím p95 ≤ 16 ms (K5); file 5 MB mở được.
- **Ước lượng:** 1.5 d

### P5-T02 · Quản lý tab editor
- **Thực hiện:** tab gắn với session (màu tag connection), tiêu đề = tên file hoặc "Query N", dấu `●` khi chưa lưu, biểu tượng transaction đang mở / đang chạy; mở/đóng/đổi thứ tự (kéo-thả), `Ctrl+T` tab mới, `Ctrl+W` đóng, `Ctrl+Tab` chuyển tab, menu chuột phải (Close Others / Close to the Right / Rename / Reveal file); mỗi tab có trạng thái riêng: nội dung, con trỏ, scroll, tập kết quả, schema hiện tại; đóng tab có transaction đang mở → hỏi Commit/Rollback/Hủy.
- **Ước lượng:** 1 d

### P5-T03 · Phát hiện câu lệnh trong editor
- **Thực hiện:** dùng `qf-sql` splitter biên dịch sang **WASM** (`wasm-bindgen`) để chạy ngay trong UI → không round-trip IPC mỗi lần di chuyển con trỏ (ADR: so sánh với IPC; WASM giúp 1 nguồn logic duy nhất). Hàm `statementAt(cursor)`, `statementsInRange(selection)`; cập nhật tăng dần theo thay đổi văn bản (chỉ quét lại từ vùng bị sửa).
- **Tiêu chí chấp nhận:** kết quả giống hệt splitter native (test so sánh trên cùng bộ case); ≤ 2 ms cho file 10k dòng sau mỗi lần sửa.
- **Ước lượng:** 1 d

### P5-T04 · Engine thực thi (backend)
- **Thực hiện:**
  1. Command `execute(tab_id, sql_text, mode: All | Selection | Current, options{row_limit, stop_on_error})` → tạo task Query.
  2. Split → với mỗi câu: classify (`SELECT`/`SHOW`/`DESCRIBE`/`EXPLAIN`/`CALL`/DML/DDL/`USE`/`SET`/Transaction/Khác).
  3. Áp row limit (P5-T10) cho `SELECT` hợp lệ; chạy bằng `query_iter` (text protocol), đẩy dòng vào ResultStore (P6-T01).
  4. Mỗi câu sinh `StatementResult { index, sql_preview, kind, duration_ms, fetch_ms, rows_affected, last_insert_id, warnings_count, result_ids[] (nhiều result set với CALL), error? }`; tự lấy `SHOW WARNINGS` khi `warnings_count > 0`.
  5. `stop_on_error=true` → dừng ở câu lỗi đầu tiên; ngược lại chạy tiếp và tổng kết.
  6. Câu `USE x` → cập nhật schema của tab; câu DDL → invalidate metadata (P4-T02).
  7. Hàng đợi theo tab: một tab chỉ chạy 1 lô tại một thời điểm.
- **Tiêu chí chấp nhận:** integration test: script 100 câu hỗn hợp; procedure trả về nhiều result set; câu lỗi ở giữa với cả hai chế độ.
- **Ước lượng:** 2 d

### P5-T05 · UI thực thi & tiến trình
- **Thực hiện:** toolbar của editor: **Execute** (⚡, = `Ctrl+F5`), **Execute Current** (`Ctrl+Enter`), **Stop** (chỉ bật khi đang chạy), **Explain** (P10), **Format**, combobox **Limit** (P5-T10), toggle *Stop on error*, toggle *Auto-commit*, nút Commit/Rollback (khi auto-commit tắt). Thanh tiến trình theo quy tắc ở Master Plan mục 2 (`k/N` câu; một câu: giai đoạn + đồng hồ + số dòng đã fetch); status bar hiển thị thời gian chạy.
- **Tiêu chí chấp nhận:** E2E: chạy script 20 câu → % tăng 5 % mỗi câu; nhấn Stop giữa chừng.
- **Ước lượng:** 1 d

### P5-T06 · Phím tắt editor
- **Thực hiện** (đăng ký qua registry P2-T13, ngữ cảnh `editor`):
  - `Ctrl+F5` → execute selection hoặc toàn bộ script.
  - `Ctrl+Enter` → execute câu tại con trỏ.
  - `Ctrl+D` → nhân bản dòng: chép dòng chứa con trỏ (hoặc mọi dòng của vùng chọn) xuống ngay bên dưới, con trỏ giữ nguyên cột trên dòng mới; đa con trỏ → áp dụng cho từng con trỏ; một bước undo duy nhất.
  - `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+O` (P5-T07).
  - `Ctrl+Shift+F` → format (P5-T08). `Ctrl+Space` → gợi ý. `Ctrl+/` → comment/uncomment dòng (`-- `). `Esc` khi đang chạy → không dừng (tránh bấm nhầm), dừng phải bấm Stop hoặc `Ctrl+Shift+F5` (đề xuất).
  - Ghi đè keymap mặc định của CodeMirror có xung đột (`Ctrl+D` = selectNextOccurrence → chuyển sang `Ctrl+Alt+D`).
- **Tiêu chí chấp nhận:** unit test `Ctrl+D` cho: dòng giữa, dòng cuối không có `\n`, vùng chọn nhiều dòng, đa con trỏ, CRLF.
- **Ước lượng:** 0.5 d

### P5-T07 · Lưu & mở file `.sql`
- **Thực hiện:** `Ctrl+S` lần đầu → dialog Save (filter `*.sql`, tự thêm đuôi `.sql`, tên gợi ý theo tiêu đề tab); những lần sau ghi đè file đã gắn; `Ctrl+Shift+S` Save As; `Ctrl+O` mở file (UTF-8; phát hiện BOM/UTF-16 và cảnh báo encoding khác); ghi file **atomic** (ghi file tạm rồi rename); phát hiện file bị thay đổi bên ngoài khi tab được focus → hỏi reload. Đọc/ghi file thực hiện ở Rust.
- **Ước lượng:** 0.5 d

### P5-T08 · Format SQL
- **Thực hiện:** `sql-formatter` (dialect `mysql`): format vùng chọn hoặc cả tab; tùy chọn: keyword case (upper/lower/preserve), indent 2/4, độ dài dòng, `linesBetweenQueries`; giữ nguyên khối `DELIMITER` (tách theo splitter rồi format từng câu, bỏ qua thân routine nếu formatter không hỗ trợ an toàn); nếu formatter lỗi → không thay đổi văn bản và báo lỗi; undo được bằng 1 bước.
- **Tiêu chí chấp nhận:** test: format không làm thay đổi ngữ nghĩa (so sánh chuỗi token sau khi bỏ whitespace) trên 200 câu mẫu.
- **Ước lượng:** 0.5 d

### P5-T09 · Intelligent SQL Suggestion
- **Thực hiện:**
  1. **Context analyzer** (`qf-sql::context`, chạy WASM): từ token trước con trỏ xác định ngữ cảnh: sau `FROM/JOIN/UPDATE/INTO/TABLE` → bảng/view (kèm `schema.`); sau `SELECT`, `WHERE`, `ON`, `SET`, `GROUP/ORDER BY` → cột của các bảng trong câu + hàm + keyword; sau `alias.` hoặc `table.` → cột của bảng đó (giải alias trong FROM/JOIN, kể cả subquery/CTE đơn giản); sau `CALL` → procedure; sau `USE` → schema; trong `INSERT INTO t (` → cột của t.
  2. **Nguồn dữ liệu:** metadata cache theo session (P4-T02) đẩy sang UI theo schema dạng nén; danh mục keyword & built-in function MySQL 8 (có chữ ký hàm + mô tả ngắn EN/VI, dùng lại ở P10).
  3. **Xếp hạng:** khớp tiền tố > khớp từng phần (fuzzy) > tần suất dùng gần đây; ưu tiên schema mặc định; hiển thị icon loại + kiểu dữ liệu cột + chữ ký hàm.
  4. Snippet: `sel` → `SELECT * FROM `, `ins`, `upd`, `del`, `jn` (dùng lại ở P10-T09).
  5. Kích hoạt tự động sau 1 ký tự với debounce 50 ms, hoặc `Ctrl+Space`; tắt được trong Settings; tùy chọn tự viết hoa keyword.
- **Tiêu chí chấp nhận:** K6 (≤ 100 ms với 5k bảng/100k cột); ≥ 60 test case ngữ cảnh (alias, JOIN nhiều bảng, subquery, CTE, backtick, nhiều schema).
- **Ước lượng:** 3 d

### P5-T10 · Giới hạn số dòng theo connection
- **Thực hiện:** combobox Limit trên toolbar: `Don't Limit`, 10, 50, 100, 200, 500, 1000 (mặc định), 2000, 5000, 10000, 50000, tùy chỉnh; giá trị lưu vào `connections.row_limit` của **connection** ngay khi thay đổi → áp dụng cho các lần chạy tiếp theo ở mọi tab của connection đó; status bar và thanh thông tin kết quả hiển thị "Limit: 1000". Quy tắc áp dụng (`qf-sql::transform`): chỉ áp với câu `SELECT` cấp ngoài cùng **không** có `LIMIT`, không có `INTO` (`INTO OUTFILE/@var`), không phải `FOR UPDATE … ` trong transaction (vẫn áp nhưng cảnh báo), không áp cho `UNION` nếu chưa bọc ngoặc (bọc ngoặc toàn bộ: `SELECT * FROM (...) AS qf LIMIT n` là sai với ORDER BY bên trong → thay vào đó thêm `LIMIT` vào cuối câu, vì MySQL áp LIMIT cuối cho toàn bộ UNION). Phân trang (P6-T06) dùng `LIMIT offset, n`.
- **Tiêu chí chấp nhận:** ≥ 40 test case transform (có/không LIMIT, UNION, subquery có LIMIT, comment cuối câu, `;` cuối, `FOR UPDATE`, `LOCK IN SHARE MODE`, CTE `WITH`).
- **Ước lượng:** 1 d

### P5-T11 · Dừng truy vấn an toàn
- **Thực hiện:**
  1. Stop → backend gửi `KILL QUERY <thread_id của tab conn>` trên **control conn** (không phải `KILL CONNECTION`); đồng thời hủy task (dừng các câu còn lại trong lô).
  2. Tab conn nhận lỗi 1317 → đánh dấu câu là *Cancelled* (không phải Failed); conn vẫn dùng tiếp được.
  3. Thông tin sau khi dừng: câu bị dừng, thời gian đã chạy, số dòng đã fetch (vẫn hiển thị phần kết quả đã nhận), số câu đã hoàn tất trước đó.
  4. Cảnh báo phù hợp: nếu đang trong transaction tường minh → "Transaction vẫn đang mở; các câu trước đó chưa commit" + nút Rollback/Commit; nếu câu bị dừng là DDL/`ALTER TABLE` → giải thích MySQL sẽ rollback thao tác DDL nguyên tử (InnoDB, MySQL 8 atomic DDL) nhưng có thể mất thời gian; với bảng MyISAM, thay đổi đã ghi **không** được hoàn tác.
  5. Nếu control conn không dùng được (mất kết nối) → fallback: đóng socket của tab conn (server sẽ tự hủy query khi phát hiện client ngắt) và thông báo.
  6. Với query đang ở giai đoạn fetch (server đã chạy xong) → chỉ cần ngừng đọc và drop stream.
- **Tiêu chí chấp nhận:** K9; integration test: `SELECT SLEEP(60)`, `UPDATE` lớn trong transaction (kiểm tra dữ liệu không đổi sau rollback), `ALTER TABLE` lớn bị dừng → bảng giữ nguyên cấu trúc cũ; tab khác không bị ảnh hưởng.
- **Ước lượng:** 1.5 d

### P5-T12 · Lưu & khôi phục trạng thái phiên làm việc
- **Thực hiện:**
  1. Bảng `editor_tabs(id, session_key=connection_id, title, file_path, content, is_dirty, cursor_json, scroll_top, current_schema, sort_order, updated_at)` + `workspace_state(open_connections, active_tab, layout)`.
  2. Autosave nội dung tab với debounce 1 s sau mỗi lần sửa + khi đóng app (`on_window_event CloseRequested` → flush đồng bộ trước khi thoát). Ghi trong transaction SQLite (WAL) để chịu được việc bị kill.
  3. Khi khởi động: khôi phục mọi tab (nội dung, con trỏ, scroll, file gắn kèm, trạng thái dirty), các connection đang mở trước đó được kết nối lại **lười** (khi người dùng focus tab hoặc chạy query) và áp lại schema hiện tại; connection dùng chế độ "luôn hỏi mật khẩu" → hiện prompt.
  4. **Không khôi phục**: transaction đang mở (thông báo transaction đã mất khi đóng app), kết quả query (tùy chọn: chỉ lưu SQL).
  5. Tab gắn file mà file đã bị đổi/xóa bên ngoài → hỏi người dùng.
  6. Setting "Restore previous session on startup" (mặc định bật).
- **Tiêu chí chấp nhận:** E2E: mở 5 tab trên 2 connection → kill tiến trình → mở lại → nội dung đầy đủ (trừ ≤ 1 s cuối); đóng bình thường → khôi phục 100 %.
- **Ước lượng:** 1 d
