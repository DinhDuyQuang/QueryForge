# Phase 8 — Import & Export dữ liệu (≈ 14 d)

**Mục tiêu phase:** đáp ứng mục 5.1–5.4 và tiến trình import/export (mục 12).
**Điều kiện hoàn thành:** K10, K11 đạt; test an toàn chứng minh import/export **không chặn** và **không làm thay đổi** transaction của connection khác; dump do QueryForge tạo ra import lại được bằng client `mysql` chuẩn và ngược lại.

---

### P8-T01 · Kiến trúc job export (`qf-transfer::export`)
- **Thực hiện:**
  1. `ExportJob { session, scope: Schema(s) | Tables(list) | Objects(selection), format: Sql | Csv | Json, options, target: SingleFile(path) | Folder(path, one file per table) }`.
  2. Pipeline: **reader** (job conn, `query_iter` streaming) → channel có giới hạn (backpressure, ví dụ 64 batch × 1.000 dòng) → **writer** (`BufWriter` 1 MiB, chạy trên `spawn_blocking`) → file. Nén `.gz` tùy chọn (`flate2`).
  3. Ghi vào `<file>.partial` rồi rename khi hoàn tất → hủy/lỗi không để lại file hỏng mang tên đích.
  4. Mỗi job một **job connection riêng** (P3-T11); chạy dưới dạng task (P1-T06).
- **Tiêu chí chấp nhận:** RAM của job ổn định (không tăng theo kích thước bảng) khi export bảng 10M dòng.
- **Ước lượng:** 1.5 d

### P8-T02 · An toàn transaction & cô lập (mục 5.4)
- **Thực hiện:**
  1. Export đọc nhất quán: trên job conn `SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ; START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY;` → mọi SELECT trong cùng snapshot → `COMMIT` khi xong. **Không** dùng `LOCK TABLES`/`FLUSH TABLES WITH READ LOCK` (tránh chặn người khác). Bảng không phải InnoDB (MyISAM…) → cảnh báo không đảm bảo nhất quán và cho người dùng chọn.
  2. Lưu ý: `SHOW CREATE`/metadata lock — DDL đồng thời từ người khác sẽ chờ MDL của snapshot; hiển thị thông tin này trong tài liệu và trong cảnh báo khi export lâu.
  3. Import: chạy trên job conn riêng; mọi thiết lập chỉ dùng `SET SESSION` (`foreign_key_checks`, `unique_checks`, `sql_mode`, `time_zone`, charset) và trả lại giá trị cũ sau khi xong; commit theo lô (mặc định mỗi 1.000 dòng / 1 MB) để không giữ lock lâu; tùy chọn "toàn bộ trong 1 transaction" (cảnh báo lock lâu & undo log lớn); **không bao giờ** dùng `SET GLOBAL`, `sql_log_bin`, `LOCK TABLES`.
  4. Mức ưu tiên: tùy chọn throttle (giới hạn dòng/giây) để giảm tải server khi import vào môi trường đang hoạt động.
- **Tiêu chí chấp nhận:** test tự động (P8-T13): trong lúc export/import, tab khác vẫn chạy được SELECT/UPDATE với độ trễ không đáng kể; dữ liệu export phản ánh đúng snapshot khi có ghi đồng thời.
- **Ước lượng:** 1 d

### P8-T03 · SQL writer
- **Thực hiện:**
  1. Header: phiên bản QueryForge/server, thời gian, `SET NAMES utf8mb4`, lưu/khôi phục `@OLD_FOREIGN_KEY_CHECKS`, `UNIQUE_CHECKS`, `SQL_MODE`, `TIME_ZONE='+00:00'` (giống quy ước của mysqldump để TIMESTAMP được di chuyển đúng); tùy chọn `CREATE DATABASE IF NOT EXISTS` + `USE`.
  2. Thứ tự đối tượng: tables (DDL) → data → views (theo thứ tự phụ thuộc, dùng `VIEW_TABLE_USAGE` hoặc phân tích `SHOW CREATE VIEW`; fallback: tạo view tạm dạng bảng giống mysqldump) → routines → triggers → events; tùy chọn `DROP … IF EXISTS`.
  3. Data: `INSERT INTO \`t\` (cols) VALUES (...),(...)` gộp nhiều dòng (giới hạn mỗi câu ≤ `max_allowed_packet` của đích, mặc định 1 MiB, có setting); escape chuỗi đúng chuẩn MySQL (`\0 \n \r \\ \' \" \Z`); binary/BLOB → `0x…` (hoặc `_binary` tùy chọn); BIT → `b'…'`; NULL; cột generated bị loại khỏi INSERT; tùy chọn `INSERT IGNORE` / `REPLACE`; bỏ qua dữ liệu (chỉ cấu trúc).
  4. Routines/triggers bọc `DELIMITER ;;` … `DELIMITER ;`.
- **Tiêu chí chấp nhận:** round-trip: export `qf_test` → import vào schema mới → checksum từng bảng (`CHECKSUM TABLE` + so sánh `SHOW CREATE`) bằng nhau; file import được bằng client `mysql` chuẩn.
- **Ước lượng:** 2 d

### P8-T04 · CSV writer
- **Thực hiện:** RFC 4180; tùy chọn delimiter (`,` `;` `\t` `|`), quote char, cách escape (double quote / backslash), header on/off, line ending (LF/CRLF), cách biểu diễn NULL (`\N` / rỗng / `NULL`), encoding UTF-8 (tùy chọn BOM để mở bằng Excel), binary → hex/base64; mỗi bảng 1 file khi export nhiều bảng.
- **Ước lượng:** 0.75 d

### P8-T05 · JSON writer
- **Thực hiện:** 2 chế độ: *JSON array of objects* (pretty/compact) và *NDJSON* (mỗi dòng một object — phù hợp dữ liệu lớn); ánh xạ kiểu: số nguyên → number (BIGINT vượt 2^53 → string để không mất độ chính xác, có tùy chọn), DECIMAL → string (mặc định) hoặc number, cột JSON → nhúng nguyên object, binary → base64, NULL → null, ngày giờ → chuỗi ISO giữ nguyên giá trị server; có metadata tùy chọn (`{"table":…, "columns":[…], "rows":[…]}`).
- **Ước lượng:** 0.75 d

### P8-T06 · Tùy chọn đối tượng & loại bỏ DEFINER
- **Thực hiện:**
  1. Checkbox: Export Stored Procedures · Export Functions · Export Views · (bổ sung) Triggers · Events · Remove DEFINER from Stored Procedures/Functions · Remove DEFINER from Views · (bổ sung) Remove DEFINER from Triggers/Events · Structure only / Data only / Structure + Data · Add DROP statements · Create schema.
  2. `qf-sql::transform::strip_definer(ddl)`: dùng lexer để xóa đúng mệnh đề `DEFINER = user@host` (mọi dạng quote: `` `u`@`h` ``, `'u'@'h'`, `CURRENT_USER`, `CURRENT_USER()`) **chỉ ở phần header** của câu CREATE, không đụng tới chuỗi/comment trong thân; với view, giữ nguyên `SQL SECURITY` (cảnh báo: `SQL SECURITY DEFINER` + không có DEFINER → khi tạo lại, definer sẽ là user đang import).
  3. Các tùy chọn có thể truyền dạng "argument" (mục 5.3): Export wizard hiển thị lệnh tương đương dạng chuỗi tham số `--routines --no-views --strip-definer=procs,views …` và cho phép lưu/nạp **profile export** (JSON). (CLI độc lập: backlog — cần bạn xác nhận có cần không.)
- **Tiêu chí chấp nhận:** ≥ 30 test case strip DEFINER (kể cả chuỗi `'DEFINER=…'` trong thân phải giữ nguyên).
- **Ước lượng:** 1 d

### P8-T07 · Export Wizard UI
- **Thực hiện:** các bước: (1) Chọn connection/schema + đối tượng — cây checkbox Schema → Tables / Views / Procedures / Functions / Triggers / Events, có ô tìm kiếm, chọn tất cả/bỏ chọn, hiển thị dung lượng ước lượng; (2) Định dạng & tùy chọn (P8-T03..T06), lưu/nạp profile; (3) Đích: 1 file hoặc thư mục (mỗi bảng 1 file), tên file mẫu `{schema}_{table}_{date}`, nén gz; (4) Tóm tắt; (5) Chạy với progress (P8-T09) và báo cáo cuối (thời gian, số dòng, kích thước, cảnh báo); nút "Open folder".
- **Ước lượng:** 1.5 d

### P8-T08 · Export riêng từng bảng
- **Thực hiện:** context menu Table → "Export Table…" mở wizard rút gọn (bỏ bước chọn đối tượng); chọn nhiều bảng trong tree → "Export Selected Tables…"; tùy chọn mệnh đề `WHERE` để export một phần dữ liệu (validate bằng EXPLAIN trước khi chạy).
- **Ước lượng:** 0.5 d

### P8-T09 · Tiến trình %, trạng thái, lỗi, hủy
- **Thực hiện:** tổng khối lượng = Σ số dòng ước lượng (`TABLE_ROWS`; tùy chọn "đếm chính xác" bằng `COUNT(*)` trước khi export); progress = dòng đã ghi / tổng (chặn ≤ 99 % cho tới khi đóng file thành công); hiển thị: bảng đang xử lý (k/N), dòng/giây, MB đã ghi, thời gian còn lại ước tính; Task Center giữ lịch sử job; hủy → dừng reader, rollback snapshot, xóa `.partial`; lỗi → thông báo theo bảng/đối tượng, tùy chọn "bỏ qua đối tượng lỗi và tiếp tục"; log chi tiết của job lưu kèm (không chứa secret).
- **Ước lượng:** 1 d

### P8-T10 · Import SQL
- **Thực hiện:** đọc streaming file `.sql`/`.sql.gz` bằng splitter streaming (P1-T08, hỗ trợ `DELIMITER`, version comment); chọn schema đích (`USE` hoặc giữ `USE` có trong file — tùy chọn); thực thi tuần tự trên job conn; tùy chọn *Stop on error* / *Continue and log*; progress theo byte đã đọc / kích thước file (gz: theo byte nén); thống kê số câu, số lỗi; sửa giới hạn: câu lớn hơn `max_allowed_packet` → báo lỗi rõ ràng kèm gợi ý.
- **Tiêu chí chấp nhận:** import dump của `mysqldump` (sakila, world) và của chính QueryForge thành công; K11.
- **Ước lượng:** 1.5 d

### P8-T11 · Import CSV/JSON
- **Thực hiện:** preview 100 dòng đầu; tự nhận diện delimiter/header/encoding (người dùng sửa được); **mapping cột** nguồn → cột bảng đích (tự khớp theo tên, bỏ qua cột, giá trị hằng); đích: bảng có sẵn hoặc tạo bảng mới (đề xuất kiểu dữ liệu từ mẫu, người dùng duyệt DDL); chế độ INSERT / INSERT IGNORE / REPLACE / UPSERT (`ON DUPLICATE KEY UPDATE`); chèn theo lô multi-row (prepared, ~1.000 dòng/lô, theo kích thước gói tin); đường nhanh tùy chọn `LOAD DATA LOCAL INFILE` (chỉ khi server bật `local_infile`, dùng handler của `mysql_async` giới hạn đúng file người dùng chọn); chuyển đổi: chuỗi rỗng → NULL, định dạng ngày tùy chỉnh, trim; dòng lỗi ghi ra file `*.errors.csv` kèm lý do.
- **Tiêu chí chấp nhận:** import 1M dòng CSV; dữ liệu có dấu nháy, xuống dòng trong field, Unicode; JSON array & NDJSON.
- **Ước lượng:** 2 d

### P8-T12 · Import Wizard UI
- **Thực hiện:** các bước: chọn file (định dạng tự nhận diện theo đuôi/nội dung) → đích (connection/schema/bảng) → tùy chọn (transaction/lô, FK checks, chế độ lỗi) → mapping (CSV/JSON) → tóm tắt → chạy với progress & báo cáo; mở được từ context menu Schema/Table.
- **Ước lượng:** 1 d

### P8-T13 · Test an toàn & benchmark
- **Thực hiện:**
  1. Test đồng thời: tab A giữ transaction mở có `UPDATE` trên bảng X; export schema chứa X → export không bị chặn (MVCC đọc snapshot) và không thấy dữ liệu chưa commit của A; tab B chạy SELECT liên tục → p95 độ trễ tăng ≤ 20 % so với không có export (localhost).
  2. Import không đổi biến session/global của connection khác (kiểm tra `@@GLOBAL.foreign_key_checks` trước/sau).
  3. Hủy giữa chừng → không còn file `.partial`, không còn transaction mở (`information_schema.INNODB_TRX`).
  4. Benchmark K10/K11 so với `mysqldump`/`mysql` trên dataset 1 GB, ghi `docs/perf/import-export.md`.
- **Ước lượng:** 1 d
