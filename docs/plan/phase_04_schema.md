# Phase 4 — Schema Navigator & quản lý đối tượng (≈ 16 d)

**Mục tiêu phase:** đáp ứng mục 4.1–4.4 (4.5 ở P12).
**Điều kiện hoàn thành:** duyệt schema có 5.000 bảng mượt; mọi thao tác DDL đều đi qua dialog **Review SQL** trước khi thực thi; context menu đầy đủ cho Schema / nhóm đối tượng / Table / View / Procedure / Function.

---

### P4-T01 · Truy vấn metadata (`qf-db::meta`)
- **Thực hiện:** các hàm async chạy trên **control connection**:
  - `list_schemas()` ← `information_schema.SCHEMATA` (charset, collation); ẩn/hiện schema hệ thống (`mysql`, `sys`, `performance_schema`, `information_schema`) theo setting.
  - `list_tables(schema)` ← `information_schema.TABLES` (`TABLE_TYPE='BASE TABLE'`, engine, `TABLE_ROWS` ước lượng, data/index length, comment, create time, collation).
  - `list_views`, `list_routines` (`ROUTINES` với `ROUTINE_TYPE` PROCEDURE/FUNCTION), `list_triggers`, `list_events`.
  - `list_columns(schema, table)` ← `COLUMNS` (`ORDINAL_POSITION`, `COLUMN_TYPE`, `IS_NULLABLE`, `COLUMN_KEY`, `COLUMN_DEFAULT`, `EXTRA`, `GENERATION_EXPRESSION`, comment, charset).
  - `list_indexes` ← `STATISTICS`; `list_foreign_keys` ← `KEY_COLUMN_USAGE` + `REFERENTIAL_CONSTRAINTS`.
  - `get_create(kind, schema, name)` ← `SHOW CREATE TABLE/VIEW/PROCEDURE/FUNCTION/TRIGGER/EVENT`.
  - `list_columns_bulk(schema)`: một query cho cả schema (phục vụ autocomplete — P5-T09).
  - Mọi định danh đều quote bằng hàm `quote_ident` (escape backtick) trong `qf-sql`; tham số giá trị dùng prepared parameter.
- **Tiêu chí chấp nhận:** integration test trên `qf_test` (tên có Unicode, backtick, khoảng trắng); schema 5.000 bảng → `list_tables` ≤ 500 ms (localhost).
- **Ước lượng:** 1.5 d

### P4-T02 · Metadata cache & refresh
- **Thực hiện:** cache trong Rust theo `session → schema → object kind`, nạp lười theo node được mở; `Refresh` theo cấp (toàn bộ / schema / nhóm / đối tượng); tự refresh đối tượng liên quan sau khi chạy DDL từ app (dựa trên classifier của `qf-sql`: `CREATE/ALTER/DROP/RENAME TABLE` ...); invalidation phát event `meta-changed` tới UI và autocomplete.
- **Tiêu chí chấp nhận:** sau `CREATE TABLE` từ editor, bảng xuất hiện trong tree mà không cần refresh thủ công.
- **Ước lượng:** 1 d

### P4-T03 · Navigator tree UI
- **Thực hiện:** cây `Schema → [Tables | Views | Stored Procedures | Functions] → đối tượng → (Table: Columns, Indexes, Foreign Keys, Triggers)`; dùng `Tree` virtualized (P2-T11); ô filter (lọc theo tên, có wildcard, phạm vi schema hoặc toàn bộ); schema mặc định in **đậm**; số lượng đối tượng hiển thị ở mỗi nhóm; điều hướng bàn phím (↑↓←→, Enter = mở, F2 = alter, Del = drop có xác nhận); double-click bảng → mở `SELECT` (có limit) trong editor.
- **Tiêu chí chấp nhận:** 5.000 bảng + filter phản hồi ≤ 50 ms mỗi phím gõ.
- **Ước lượng:** 1.5 d

### P4-T04 · Hệ thống context menu theo loại đối tượng
- **Thực hiện:** định nghĩa menu dạng dữ liệu (`MenuItem { id, labelKey, icon, shortcut?, when(ctx), danger? }`) → dễ test. Danh sách (tham khảo Workbench):
  - **Schema:** Set as Default Schema · Filter to This Schema · Schema Inspector · Create Schema… · Alter Schema… · Drop Schema… · Copy to Clipboard (Name / Create Statement) · Send to SQL Editor (Create Statement) · Export Schema… · Import into Schema… · Create Diagram · Schema Transfer… · Refresh All.
  - **Nhóm Tables:** Create Table… · Export All Tables… · Refresh. **Nhóm Views:** Create View… · Refresh. **Nhóm Procedures/Functions:** Create Stored Procedure/Function… · Refresh.
  - **Table:** Select Rows – Limit N · Table Inspector · Copy to Clipboard (Name / Select All / Insert / Update / Delete / Create Statement) · Send to SQL Editor (tương tự) · Create Table… · Create Table Like… · Alter Table… · Table Maintenance (Analyze / Optimize / Check / Checksum) · Truncate Table… · Drop Table… · Export Table… · Import Data… · Refresh.
  - **View:** Select Rows · Copy/Send Create Statement · Create View… · Alter View… · Drop View… · Refresh.
  - **Procedure/Function:** Execute… (P7) · Copy/Send Create Statement · Copy CALL/SELECT statement · Create… · Alter… · Drop… · Refresh.
  - Mục không khả dụng (thiếu quyền, MariaDB không hỗ trợ) hiển thị mờ kèm tooltip lý do.
- **Tiêu chí chấp nhận:** unit test `when()` cho từng loại; E2E click qua từng mục chính.
- **Ước lượng:** 1.5 d

### P4-T05 · Set as Default Schema
- **Thực hiện:** command `set_default_schema(session, schema)` → chạy `USE` trên control conn và mọi tab conn đang tồn tại (tab conn tạo sau sẽ tự áp dụng); cập nhật status bar, tree (in đậm), editor (autocomplete ưu tiên schema này); nếu một tab đang chạy query → áp dụng khi tab rảnh (xếp hàng đợi), không chen ngang; câu `USE x` người dùng tự chạy trong tab chỉ đổi schema của tab đó (hiển thị trên tab). Chỉ có hiệu lực trong phiên hiện tại; *Default Schema* trong cấu hình connection (P3-T09) là giá trị ban đầu.
- **Tiêu chí chấp nhận:** integration test: đặt schema B → `SELECT DATABASE()` ở mọi tab trả về B.
- **Ước lượng:** 0.5 d

### P4-T06 · Hover Table → hiển thị thông tin cột
- **Thực hiện:** hover trên node Table 400 ms → tooltip-card: tên bảng, engine, số dòng ước lượng, bảng cột (tên · kiểu · NULL/NOT NULL · PK/UK/FK icon · default · extra), tối đa 30 cột kèm "+N cột nữa"; dữ liệu lấy từ cache, chưa có thì nạp nền và hiện loading; đóng khi rời chuột/Esc; cũng hiện được bằng bàn phím (Ctrl+I).
- **Tiêu chí chấp nhận:** tooltip hiện ≤ 100 ms khi đã có cache; không chặn thao tác tree.
- **Ước lượng:** 0.5 d

### P4-T07 · Schema Inspector, Create/Alter/Drop Schema
- **Thực hiện:** Inspector dạng tab: *Info* (charset, collation, số bảng/view/routine, tổng data/index size), *Tables* (danh sách có size, rows, engine, sắp xếp được), *Columns*, *Indexes*, *Triggers*, *Views*, *Routines*, *DDL*. Dialog Create/Alter Schema (tên, charset, collation, `ENCRYPTION` nếu server hỗ trợ). Drop Schema: hiển thị số đối tượng sẽ bị xóa, yêu cầu gõ lại tên schema để xác nhận.
- **Ước lượng:** 1.5 d

### P4-T08 · Table Editor (Create / Alter Table)
- **Mục tiêu:** mục 4.4 "Context menu của Table phải có tùy chọn tạo Table mới, tham khảo MySQL Workbench".
- **Thực hiện:**
  1. Header: Table Name, Schema, Charset/Collation, Engine, Comment.
  2. Tab **Columns**: grid với cột Name · Datatype (combobox có gợi ý kiểu + validate tham số như `VARCHAR(n)`, `DECIMAL(p,s)`, `ENUM('a','b')`) · PK · NN · UQ · B · UN · ZF · AI · G (generated, kèm expression + VIRTUAL/STORED) · Default/Expression · Comment; thêm/xóa/đổi thứ tự cột (kéo-thả); phần chi tiết cột phía dưới (charset/collation của cột).
  3. Tab **Indexes**: tên, loại (INDEX/UNIQUE/FULLTEXT/SPATIAL/PRIMARY), các cột + thứ tự + độ dài prefix + ASC/DESC, visible/invisible (8.0), comment.
  4. Tab **Foreign Keys**: tên, bảng tham chiếu (cho phép khác schema), cặp cột, ON UPDATE / ON DELETE; kiểm tra kiểu dữ liệu tương thích & index.
  5. Tab **Triggers**: danh sách BEFORE/AFTER × INSERT/UPDATE/DELETE, soạn thân trigger bằng mini editor.
  6. Tab **Options**: row format, `AUTO_INCREMENT`, stats, checksum, `KEY_BLOCK_SIZE`… (chỉ những mục được hỗ trợ).
  7. **DDL generator** (`qf-sql::ddl`): Create → `CREATE TABLE`; Alter → so sánh model cũ/mới → `ALTER TABLE` tối thiểu (ADD/MODIFY/CHANGE/DROP COLUMN, đổi tên cột bằng `RENAME COLUMN` (8.0), ADD/DROP INDEX, ADD/DROP FOREIGN KEY, `ALGORITHM/LOCK` mặc định); trigger thay đổi → `DROP TRIGGER` + `CREATE TRIGGER`.
  8. Apply → dialog Review SQL (P4-T11).
  9. *Create Table Like*: `CREATE TABLE new LIKE old`.
- **Tiêu chí chấp nhận:** test round-trip: tạo bảng bằng editor → `SHOW CREATE TABLE` → mở lại editor → không sửa gì → generator sinh **0 câu lệnh**; ≥ 40 test case cho ALTER generator.
- **Ước lượng:** 4 d

### P4-T09 · Các thao tác trên Table
- **Thực hiện:** Select Rows (sinh `SELECT * FROM \`s\`.\`t\`` và áp row limit, mở tab mới hoặc tab hiện tại); Copy statements (INSERT/UPDATE/DELETE có placeholder theo từng cột); Truncate/Drop (Review SQL + xác nhận nguy hiểm; cảnh báo FK đang tham chiếu tới bảng); Table Maintenance (`ANALYZE/OPTIMIZE/CHECK/CHECKSUM TABLE` → kết quả trong Result tab); Table Inspector (Info, Columns, Indexes, FK, Triggers, DDL, ước lượng kích thước).
- **Ước lượng:** 1.5 d

### P4-T10 · Editor cho View / Procedure / Function
- **Thực hiện:** mở tab editor dạng đối tượng (CodeMirror) với template: View → `CREATE OR REPLACE VIEW` (thuộc tính ALGORITHM, SQL SECURITY, DEFINER tùy chọn, CHECK OPTION); Procedure/Function → template có `DELIMITER $$`, tham số, `DETERMINISTIC`/`READS SQL DATA`, comment có quy ước `@param` (liên kết P7). Alter: nạp `SHOW CREATE` → khi Apply chạy `DROP … IF EXISTS` + `CREATE` trong Review SQL (cảnh báo: quyền đã GRANT trên routine sẽ mất khi drop — đúng hành vi MySQL). Drop có xác nhận.
- **Tiêu chí chấp nhận:** integration test tạo/sửa/xóa view & routine; lỗi cú pháp hiển thị đúng dòng.
- **Ước lượng:** 1.5 d

### P4-T11 · Dialog "Review SQL" dùng chung
- **Thực hiện:** hiển thị script sẽ chạy (read-only, có highlight, cho phép copy hoặc chỉnh sửa nếu người dùng bật "Edit"); mức nguy hiểm (DROP/TRUNCATE → màu đỏ); nút Apply → chạy tuần tự trên control conn kèm progress; báo cáo từng câu thành công/thất bại; lưu ý DDL trong MySQL **tự commit** (không rollback được) → thông báo trước khi Apply.
- **Ước lượng:** 1 d
