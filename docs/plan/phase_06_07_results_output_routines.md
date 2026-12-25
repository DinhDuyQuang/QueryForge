# Phase 6 — SQL Table Result & Output Panel (≈ 13 d)

**Mục tiêu phase:** đáp ứng mục 7 và 8.
**Điều kiện hoàn thành:** đạt K7, K8; hiển thị "100 / 9.267 rows" đúng ví dụ trong yêu cầu; sửa cell và Apply sinh SQL chính xác chỉ với bảng có khóa định danh dòng.

---

### P6-T01 · ResultStore (Rust)
- **Thực hiện:** `ResultSet { id, columns: Vec<ColumnMeta>, rows: Vec<Row>, source: Option<SourceTable>, truncated, fetched_at }`; `Row` lưu gọn (`Box<[Option<Box<[u8]>>]>` hoặc arena), giữ nguyên bytes text protocol; `ColumnMeta { name, org_name, table, org_table, schema, type_name (map từ `ColumnType` + flags + length + decimals: INT UNSIGNED, VARCHAR(255), DECIMAL(10,2), DATETIME(6), JSON, BLOB…), nullable, is_pk, is_unique, is_binary, charset }`; command `get_rows(result_id, offset, count)`; giới hạn bộ nhớ toàn cục (mặc định 512 MB, có setting) → vượt ngưỡng thì ngừng fetch và đánh dấu `truncated` + cảnh báo; giải phóng khi đóng tab kết quả/tab editor; mã hóa IPC dạng cột/mảng gọn (không lặp tên cột ở mỗi dòng).
- **Tiêu chí chấp nhận:** 1M dòng × 10 cột ≈ dữ liệu thực + overhead ≤ 30 % (đo); `get_rows` 200 dòng ≤ 5 ms.
- **Ước lượng:** 1.5 d

### P6-T02 · Result Grid ảo hóa (virtualized)
- **Thực hiện:** grid tự viết: virtualization theo hàng & cột (chỉ render vùng nhìn thấy + buffer), header cố định, cột số thứ tự cố định bên trái; resize cột (kéo, double-click = auto-fit theo mẫu 200 dòng), đổi thứ tự cột (kéo-thả, chỉ trên view); chọn cell/dải/hàng/cột, `Ctrl+A`, `Ctrl+C` (TSV), `Ctrl+Shift+C` (copy kèm header); điều hướng bằng phím mũi tên/PageUp/PageDown/Home/End; giá trị `NULL` hiển thị dạng badge mờ; chuỗi dài bị cắt (ellipsis) + tooltip; BLOB hiển thị `BLOB (12.4 KB)`; số căn phải; cache cửa sổ dòng ở UI (LRU theo block 500 dòng).
- **Tiêu chí chấp nhận:** K8 (≥ 55 fps) trên Windows và Linux (WebKitGTK); không long-task > 50 ms khi cuộn.
- **Ước lượng:** 3 d

### P6-T03 · Tiêu đề cột: tên + kiểu dữ liệu
- **Thực hiện:** header 2 dòng: tên cột (đậm) và kiểu dữ liệu (mờ, nhỏ hơn) + icon PK/FK/UK nếu xác định được bảng nguồn; tooltip hiển thị `schema.table.column`, nullable, charset/collation; tùy chọn ẩn dòng kiểu dữ liệu để tiết kiệm diện tích.
- **Ước lượng:** 0.5 d

### P6-T04 · Đánh số thứ tự dòng (cấu hình trong Settings)
- **Thực hiện:** cột `#` tăng dần (1-based, tiếp nối giữa các trang: trang 2 với limit 100 bắt đầu từ 101), bật/tắt bằng `grid.show_row_numbers` trong Settings (P2-T12); click vào số thứ tự = chọn cả hàng.
- **Ước lượng:** 0.25 d

### P6-T05 · Sắp xếp khi nhấn column header
- **Thực hiện:** click lần 1 ASC → lần 2 DESC → lần 3 bỏ sắp xếp (về thứ tự gốc); `Shift+click` = sắp xếp nhiều cột; sort thực hiện trong Rust theo kiểu (số nguyên/thập phân dùng so sánh số chính xác — DECIMAL so sánh dạng chuỗi số không qua f64; ngày giờ; chuỗi theo collation đơn giản hóa (Unicode, không phân biệt hoa thường với collation `_ci`); NULL luôn đứng đầu khi ASC — giống MySQL); mũi tên chỉ hướng trên header; chú thích "Chỉ sắp xếp dữ liệu đã tải (trang hiện tại)" khi có phân trang + liên kết "Sort trên server" (chạy lại query bọc `ORDER BY`).
- **Tiêu chí chấp nhận:** sort 100k dòng ≤ 300 ms; test thứ tự cho DECIMAL, BIGINT UNSIGNED, DATETIME, NULL.
- **Ước lượng:** 1 d

### P6-T06 · Phân trang & tổng số dòng
- **Thực hiện:**
  1. Thanh thông tin dưới grid: **"100 / 9.267 rows"** (theo định dạng số của locale) · "Limit: 100" · "Page 1 / 93" · nút `|< < > >|` · ô nhập số trang · thời gian chạy/fetch.
  2. Total: với câu `SELECT` đã được áp limit tự động → task Count chạy `SELECT COUNT(*) FROM (<câu gốc không limit>) AS qf_c` trên control conn, có timeout `grid.count_timeout_s` (dùng `MAX_EXECUTION_TIME` hint cho SELECT trên MySQL 8, và KILL QUERY khi quá hạn); trong lúc đếm hiển thị "100 / … rows"; timeout → "100 / ? rows" + nút "Count"; nếu số dòng trả về < limit thì total = số dòng, không cần đếm.
  3. Chuyển trang → chạy lại câu gốc với `LIMIT offset, n` trên tab conn (có progress, có thể Stop); câu có `LIMIT` do người dùng tự viết → không phân trang tự động, hiển thị "N rows".
  4. Cảnh báo nhỏ khi query không có `ORDER BY` (thứ tự giữa các trang có thể không ổn định).
  5. Câu không phải SELECT trả về result set (`SHOW`, `CALL`, `EXPLAIN`) → chỉ hiển thị số dòng, không phân trang.
- **Tiêu chí chấp nhận:** integration test với bảng 9.267 dòng, limit 100 → hiển thị đúng "100 / 9,267" (en) / "100 / 9.267" (vi), 93 trang; trang cuối có 67 dòng.
- **Ước lượng:** 1.5 d

### P6-T07 · Context menu của cell
- **Thực hiện:** các mục: **Set Value to NULL** · Set to Empty String · Set to Default (`DEFAULT`) · Edit Value… (mở value editor P6-T08) · Load Value from File… / Save Value to File… (BLOB) · Copy Cell · Copy Row (TSV / JSON / INSERT statement) · Copy Column Name · Copy Selected as CSV / JSON / Markdown · Paste · Filter rows by this value (lọc phía client) · Delete Row(s) · Duplicate Row · Add Row. Các mục chỉnh sửa chỉ bật khi kết quả **editable** (P6-T09); cột `NOT NULL` → mục Set NULL bị mờ kèm tooltip lý do.
- **Ước lượng:** 1 d

### P6-T08 · Value Editor
- **Thực hiện:** dialog/panel bên phải với các chế độ: Text (giữ nguyên xuống dòng), JSON (format + validate), Hex (cho binary), Image preview (PNG/JPEG/GIF nhận diện bằng magic bytes), thông tin kích thước; ô nhập kiểm tra theo kiểu cột (số, ngày `YYYY-MM-DD`, `DATETIME`, ENUM/SET chọn từ danh sách giá trị).
- **Ước lượng:** 1 d

### P6-T09 · Chỉnh sửa dữ liệu & Apply (giống Workbench)
- **Thực hiện:**
  1. Kết quả **editable** khi: câu là `SELECT` trên **một bảng** (mọi cột lấy từ `org_table` giống nhau, không có biểu thức/GROUP BY/DISTINCT/JOIN), bảng có **PRIMARY KEY** hoặc **UNIQUE NOT NULL**, và các cột khóa đó có trong kết quả; ngược lại hiển thị "Read Only" kèm lý do.
  2. Sửa cell inline (double-click/F2/Enter) → đánh dấu cell đã sửa (màu), dòng mới, dòng bị xóa (gạch ngang).
  3. Nút **Apply** → sinh `UPDATE \`s\`.\`t\` SET col=? WHERE pk=? LIMIT 1`, `INSERT`, `DELETE … WHERE pk=? LIMIT 1` (giá trị được escape đúng kiểu; binary dùng `X'..'`; NULL) → dialog Review SQL (P4-T11) → chạy trong **một transaction** trên tab conn (nếu auto-commit đang bật thì `START TRANSACTION` … `COMMIT`; lỗi → `ROLLBACK` và giữ nguyên trạng thái chỉnh sửa); **Revert** để bỏ thay đổi.
  4. Kiểm tra `rows_affected` = 1 cho mỗi câu; khác 1 (dòng đã bị người khác sửa/xóa) → rollback và báo xung đột.
- **Tiêu chí chấp nhận:** integration test: sửa/thêm/xóa trên bảng có PK đơn, PK kép, UNIQUE; bảng không có khóa → read-only; giá trị đặc biệt (dấu `'`, `\`, Unicode, emoji, NULL, binary).
- **Ước lượng:** 2 d

### P6-T10 · Output Panel
- **Thực hiện:**
  1. Panel phía dưới, tab **Output** cạnh tab **Result**; bảng log có cột: trạng thái (icon ✓/✗/⚠/⏹) · # · Time · **Action** (câu SQL rút gọn 1 dòng, tooltip xem đầy đủ) · **Message** (ví dụ "1000 row(s) returned", "3 row(s) affected", "Error Code: 1146. Table 'x.y' doesn't exist", "Query interrupted by user") · Duration / Fetch.
  2. Tự hiện khi thực thi query; nút **Close** (ẩn) và **Toggle** (`Ctrl+J`); nút **Pin**: khi ghim, panel luôn hiển thị, giữ kích thước, không tự thu gọn (theo Open Question 4); trạng thái ghim lưu trong settings (`output.pinned`).
  3. Context menu: Copy Action / Copy Message / Copy Row / Clear; click dòng lỗi → nhảy đến vị trí câu lỗi trong editor.
  4. Log theo session, giữ tối đa 5.000 dòng (ring buffer).
- **Tiêu chí chấp nhận:** E2E kiểm tra 3 trạng thái: chưa ghim (tự mở/tự thu gọn), đã ghim, đóng thủ công.
- **Ước lượng:** 1 d

### P6-T11 · Nhiều result set & export nhanh kết quả
- **Thực hiện:** một lô sinh nhiều result → tab con `Result 1..N` (đặt tên theo câu lệnh); ghim result tab để không bị thay ở lần chạy sau; export nhanh tập kết quả hiện tại ra CSV/JSON/SQL INSERT (dùng chung writer của P8, chạy streaming từ ResultStore).
- **Ước lượng:** 0.75 d

---

# Phase 7 — Stored Procedure & tham số (≈ 4 d)

**Mục tiêu phase:** đáp ứng mục 10.

### P7-T01 · Đọc metadata tham số
- **Thực hiện:** `information_schema.PARAMETERS` (`ORDINAL_POSITION`, `PARAMETER_MODE` IN/OUT/INOUT, `PARAMETER_NAME`, `DATA_TYPE`, `DTD_IDENTIFIER` (kiểu đầy đủ, ví dụ `decimal(10,2) unsigned`), `CHARACTER_MAXIMUM_LENGTH`, `NUMERIC_PRECISION/SCALE`, `DATETIME_PRECISION`); với function: dòng `ORDINAL_POSITION=0` là kiểu trả về; `ROUTINE_COMMENT` + thân routine (`SHOW CREATE`) để trích mô tả.
- **Ước lượng:** 0.5 d

### P7-T02 · Sinh mô tả, định dạng, ví dụ cho từng tham số
- **Thực hiện:**
  1. **Mô tả:** ưu tiên (a) `@param <tên> <mô tả>` trong `ROUTINE_COMMENT`; (b) block comment `/** … @param … */` hoặc comment `-- @param` ở đầu thân routine; (c) mô tả tự sinh: "Tham số đầu vào kiểu số nguyên không dấu" (EN/VI) + chiều IN/OUT/INOUT.
  2. **Định dạng & ví dụ theo kiểu:** `TINYINT…BIGINT [UNSIGNED]` → phạm vi min..max, ví dụ `42`; `DECIMAL(p,s)` → "tối đa p chữ số, s chữ số thập phân", ví dụ `1234.56`; `FLOAT/DOUBLE`; `CHAR/VARCHAR(n)` → "tối đa n ký tự", ví dụ `'abc'`; `TEXT`; `DATE` → `YYYY-MM-DD` ví dụ `2026-12-25`; `DATETIME(fsp)/TIMESTAMP` → `YYYY-MM-DD hh:mm:ss[.ffffff]`; `TIME`; `YEAR`; `ENUM/SET` → danh sách giá trị hợp lệ; `JSON` → ví dụ `{"key": "value"}`; `BIT(n)`; `BINARY/BLOB` → hex `0x…`; `BOOLEAN` (TINYINT(1)) → 0/1.
  3. Cho phép ghi đè ví dụ bằng `@example <tên> <giá trị>` trong comment.
- **Tiêu chí chấp nhận:** unit test cho mọi kiểu dữ liệu MySQL 8.
- **Ước lượng:** 1 d

### P7-T03 · Popup nhập tham số & kiểm tra dữ liệu
- **Thực hiện:** popup mở từ context menu "Execute…" hoặc khi người dùng chạy `CALL proc()` thiếu tham số (tùy chọn): mỗi tham số một dòng gồm tên · chiều (badge IN/OUT/INOUT) · kiểu (`DTD_IDENTIFIER`) · ô nhập phù hợp (number, date picker, select cho ENUM, textarea cho TEXT/JSON) · checkbox NULL · mô tả · định dạng · ví dụ (bấm để điền); tham số OUT không cần nhập (INOUT cần giá trị ban đầu); **validate** trước khi chạy: số nằm trong phạm vi, độ dài chuỗi (tính theo ký tự), ngày hợp lệ (kể cả năm nhuận), giá trị ENUM/SET, JSON hợp lệ, độ chính xác DECIMAL; lỗi hiển thị ngay dưới ô nhập, nút Execute bị khóa cho tới khi hợp lệ; xem trước câu SQL sẽ chạy; nhớ giá trị đã nhập gần nhất cho mỗi routine.
- **Tiêu chí chấp nhận:** E2E với procedure trong `qf_test` có đủ loại tham số.
- **Ước lượng:** 1.5 d

### P7-T04 · Thực thi & hiển thị kết quả
- **Thực hiện:** procedure → trên tab conn chạy `SET @p_inout = <giá trị>;` → `CALL s.proc(?, @p_out, @p_inout)` (giá trị IN được escape an toàn, không nối chuỗi thô) → các result set hiển thị trong result tabs → `SELECT @p_out, @p_inout` hiển thị thành tab "OUT parameters"; function → `SELECT s.fn(?, …) AS result`. Ghi vào Output panel; hỗ trợ Stop (P5-T11).
- **Tiêu chí chấp nhận:** integration test procedure có 2 result set + OUT/INOUT; function với tham số DATE/DECIMAL.
- **Ước lượng:** 1 d
