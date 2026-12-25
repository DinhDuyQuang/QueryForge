# Phase 10 — Phân tích hiệu năng query & SQL Guide (≈ 12 d)

**Mục tiêu phase:** đáp ứng mục 9.1 và 9.2. Toàn bộ chạy **offline**, dựa trên dữ liệu thật của server và bộ luật có nguồn tham chiếu (MySQL Reference Manual, mục *Optimization*).

---

## A. Đánh giá hiệu năng query (9.1)

### P10-T01 · Explain runner
- **Thực hiện:** với câu tại con trỏ: `EXPLAIN FORMAT=JSON <q>` (không thực thi, mọi loại SELECT/UPDATE/DELETE/INSERT…SELECT/REPLACE); `EXPLAIN FORMAT=TREE` (8.0.16+); `EXPLAIN ANALYZE` (8.0.18+, **thực thi thật câu lệnh** → chỉ cho phép với SELECT, hiển thị cảnh báo và có thể Stop như query thường; với DML chỉ cho phép khi người dùng xác nhận và bọc trong transaction rồi rollback); chạy trên tab conn với schema hiện tại; nhận diện phiên bản để bật/tắt tính năng.
- **Ước lượng:** 1 d

### P10-T02 · Parser kế hoạch thực thi
- **Thực hiện:** `qf-db::analyze::plan` parse JSON (`query_block`, `nested_loop`, `table` {`access_type`, `possible_keys`, `key`, `key_length`, `used_key_parts`, `rows_examined_per_scan`, `rows_produced_per_join`, `filtered`, `cost_info`, `using_filesort`, `using_temporary_table`, `attached_condition`}, `ordering_operation`, `grouping_operation`, `duplicates_removal`, `materialized_from_subquery`, `union_result`, `subqueries`, `dependent`) thành cây `PlanNode`; parse output TREE/ANALYZE (actual time, rows, loops) để so sánh ước lượng và thực tế; khác biệt MariaDB → best-effort (thiếu trường thì bỏ qua).
- **Tiêu chí chấp nhận:** test với bộ ≥ 30 output EXPLAIN thật lấy từ fixtures (join, subquery, derived, union, CTE, window function).
- **Ước lượng:** 1.5 d

### P10-T03 · Visual Explain
- **Thực hiện:** sơ đồ cây (dùng lại renderer của P11 hoặc SVG riêng): node màu theo access type (ALL/index = đỏ/cam, range = vàng, ref/eq_ref/const = xanh), độ dày cạnh theo số dòng, nhãn cost; click node → chi tiết; tab dạng bảng (EXPLAIN truyền thống) và tab Raw JSON/TREE; mở trong bottom panel cạnh Result.
- **Ước lượng:** 1.5 d

### P10-T04 · Rule engine phát hiện nguyên nhân chậm
- **Thực hiện:** mỗi luật = `{ id, severity, detect(plan, ast, meta) -> Option<Finding>, explain_key (EN/VI), docs_ref }`. Bộ luật v1:
  1. Full table scan (`access_type=ALL`) trên bảng có rows ≥ ngưỡng.
  2. Full index scan (`index`) với rows lớn.
  3. Có `possible_keys` nhưng `key=NULL`.
  4. `Using filesort` khi sắp xếp trên tập dữ liệu lớn.
  5. `Using temporary` (GROUP BY/DISTINCT/UNION).
  6. Subquery phụ thuộc (`dependent subquery`) được thực thi lặp.
  7. Join không có điều kiện / dùng join buffer (block nested loop / hash join trên bảng lớn).
  8. `filtered` thấp (index kém chọn lọc).
  9. Chỉ dùng một phần index ghép (`used_key_parts` < số cột điều kiện).
  10. Hàm bọc cột trong WHERE (ví dụ `DATE(col)=…`, `LOWER(col)`) → không dùng được index (phát hiện bằng AST từ `qf-sql`).
  11. `LIKE '%…'` (wildcard ở đầu).
  12. So sánh khác kiểu (cột chuỗi so với số) → ép kiểu ngầm (dựa trên kiểu cột trong metadata).
  13. `OR` giữa các cột khác nhau.
  14. `SELECT *` khi có cột lớn (TEXT/BLOB/JSON).
  15. `OFFSET` lớn trong LIMIT.
  16. `ORDER BY RAND()`.
  17. Ước lượng lệch nhiều so với thực tế (EXPLAIN ANALYZE) → gợi ý `ANALYZE TABLE`/histogram.
  - Mỗi finding: mô tả, vị trí (bảng/node), mức độ, hướng khắc phục, tham chiếu tài liệu.
- **Tiêu chí chấp nhận:** mỗi luật có ≥ 2 test dương tính và ≥ 1 test âm tính với dữ liệu thật trong fixtures; không có finding "bịa" khi không đủ dữ liệu (luật trả về `None`).
- **Ước lượng:** 2.5 d

### P10-T05 · Query stats, gợi ý index & báo cáo
- **Thực hiện:**
  1. **Stats khi thực thi** (tùy chọn "Collect stats"): `SHOW SESSION STATUS` trước/sau trên cùng conn → delta `Handler_read_*`, `Created_tmp_tables`, `Created_tmp_disk_tables`, `Sort_merge_passes`, `Sort_rows`, `Select_full_join`, `Select_scan`; nếu `performance_schema` khả dụng: `events_statements_history` (lock time, rows examined/sent, `NO_INDEX_USED`, `NO_GOOD_INDEX_USED`) — kiểm tra quyền và cấu hình consumer, không tự bật consumer GLOBAL.
  2. **Gợi ý index** (heuristic, có ghi rõ "đề xuất cần kiểm chứng"): cột điều kiện bằng → cột range → cột ORDER BY; bỏ qua nếu đã có index bao phủ tiền tố; ước lượng độ chọn lọc qua `INFORMATION_SCHEMA.STATISTICS.CARDINALITY`; sinh `ALTER TABLE … ADD INDEX …` mở trong Review SQL (không tự chạy).
  3. **Báo cáo "Query Analysis"**: thời gian (client), tóm tắt plan, findings theo mức độ, stats, gợi ý; nút "Re-run & compare" để so sánh trước/sau khi sửa query/thêm index.
- **Ước lượng:** 1.5 d

## B. Tài liệu & hướng dẫn cấu trúc SQL theo ngữ cảnh (9.2)

### P10-T06 · Mô hình nội dung hướng dẫn
- **Thực hiện:** nội dung dạng Markdown + front-matter (`id`, `title`, `keywords`, `statement_kinds`, `related`, `min_version`) trong `ui/src/lib/guide/{en,vi}/`; biên dịch lúc build thành index JSON (tìm kiếm full-text phía client, ví dụ minisearch); ví dụ code có nút **Insert into editor** và **Run on sample** (chạy trên schema hiện tại — chỉ cho câu SELECT).
- **Ước lượng:** 0.5 d

### P10-T07 · Viết nội dung (EN + VI)
- **Thực hiện:** các chủ đề tối thiểu theo yêu cầu: tổng quan cú pháp SELECT (mệnh đề và thứ tự thực thi logic); cách viết query (lọc, JOIN các loại, GROUP BY/HAVING, ORDER BY/LIMIT, window functions, CTE); **nested query** (scalar subquery, `IN`/`EXISTS`, correlated, derived table, `LATERAL` 8.0.14+, so sánh với JOIN); **các dạng UPDATE** (single-table, multi-table JOIN, với ORDER BY/LIMIT, dùng subquery, `UPDATE … SET col = DEFAULT`, lưu ý safe-updates); **các dạng INSERT** (VALUES nhiều dòng, `INSERT … SELECT`, `INSERT IGNORE`, `ON DUPLICATE KEY UPDATE` với alias hàng 8.0.19+, `REPLACE`, `INSERT … SET`); **các dạng DELETE** (single-table, multi-table, với JOIN, ORDER BY/LIMIT, so với `TRUNCATE`); cộng thêm: transactions, index cơ bản, kiểu dữ liệu. Mỗi chủ đề: mô tả ngắn · cú pháp · 2–5 ví dụ chạy được trên `sakila` · lỗi thường gặp · lưu ý hiệu năng. Đối chiếu từng cú pháp với MySQL 8.0/8.4 Reference Manual, ghi liên kết tham chiếu (chỉ hiển thị, không tự mở mạng).
- **Tiêu chí chấp nhận:** mọi ví dụ được kiểm tra tự động: chạy trên fixtures MySQL 8.0 & 8.4 không lỗi (test CI).
- **Ước lượng:** 3 d

### P10-T08 · Panel hướng dẫn theo ngữ cảnh
- **Thực hiện:** panel bên phải editor (bật/tắt `F1`/nút); dựa vào context analyzer (P5-T09) xác định loại câu và mệnh đề tại con trỏ (đang trong `UPDATE … JOIN`, đang viết subquery trong `WHERE`, đang ở `INSERT … ON DUPLICATE`…) → tự hiển thị mục hướng dẫn liên quan + mẫu phù hợp; tìm kiếm thủ công; ghim một mục.
- **Ước lượng:** 1 d

### P10-T09 · Snippets & hover help
- **Thực hiện:** thư viện snippet với placeholder di chuyển bằng Tab (CodeMirror snippets) cho mọi dạng UPDATE/INSERT/DELETE/subquery ở trên; hover trên keyword/hàm built-in → tooltip chữ ký + mô tả ngắn + ví dụ (dùng chung dữ liệu hàm với autocomplete); hover tên bảng/cột trong editor → kiểu dữ liệu & thông tin từ metadata.
- **Ước lượng:** 1 d
