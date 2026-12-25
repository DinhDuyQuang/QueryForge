# Phase 11 — Database Diagram (≈ 7 d)

**Mục tiêu phase:** đáp ứng mục 11 (read-only, reverse-engineer — D6).
**Điều kiện hoàn thành:** diagram 1 schema và nhiều schema (có FK chéo schema); 500 bảng vẫn thao tác mượt (≥ 30 fps khi pan/zoom); layout được lưu lại.

---

### P11-T01 · Metadata quan hệ
- **Thực hiện:** cho tập schema được chọn: bảng + cột (tên, kiểu, PK, NN, UQ, FK) + index + FK (`REFERENTIAL_CONSTRAINTS` ⨝ `KEY_COLUMN_USAGE`, bao gồm `REFERENCED_TABLE_SCHEMA` khác schema); suy ra cardinality: 1–1 nếu cột FK là UNIQUE/PK, ngược lại 1–n; nullable FK → quan hệ tùy chọn (0..1); một query bulk cho mỗi schema.
- **Ước lượng:** 0.5 d

### P11-T02 · Mô hình diagram & auto-layout trong Web Worker
- **Thực hiện:** model `{nodes: Table{id=schema.table, columns, size}, edges: FK{from cols, to cols, cardinality}}`; `elkjs` (thuật toán `layered`, hướng trái→phải, routing orthogonal) chạy trong Web Worker để không chặn UI; nhóm theo schema (ELK compound nodes / khung màu theo schema); các bảng không có quan hệ xếp dạng lưới riêng; chế độ layout: Auto / Grid / Giữ vị trí đã lưu.
- **Tiêu chí chấp nhận:** layout 500 bảng ≤ 3 s, UI không bị đứng (có spinner, hủy được).
- **Ước lượng:** 1.5 d

### P11-T03 · Render bảng & quan hệ
- **Thực hiện:** `@xyflow/svelte` với custom node Table: header (tên + schema, màu theo schema), danh sách cột (icon PK/FK/UQ, tên, kiểu, NN), thu gọn (chỉ PK/FK) / mở rộng; custom edge ký hiệu crow's foot (1, 0..1, n); hover edge → tô sáng 2 bảng và cặp cột; theme theo token màu; bật `onlyRenderVisibleElements`.
- **Ước lượng:** 1.5 d

### P11-T04 · Tương tác
- **Thực hiện:** pan/zoom (chuột, touchpad, `Ctrl +/-`, Fit view), minimap, kéo-thả bảng, chọn nhiều + căn chỉnh; tìm bảng (nhảy tới + tô sáng); lọc: chọn/bỏ schema, ẩn bảng không có quan hệ, chỉ hiển thị bảng liên quan tới bảng được chọn (n bước); context menu trên bảng: Select Rows, Table Inspector, Alter Table, Copy name (liên kết P4); mở diagram từ context menu Schema ("Create Diagram") hoặc Activity bar (chọn nhiều schema).
- **Ước lượng:** 1.5 d

### P11-T05 · Lưu layout
- **Thực hiện:** bảng `diagram_layouts(id, connection_id, name, schemas_json, positions_json, viewport_json, options_json, updated_at)`; nhiều diagram có tên cho mỗi connection; bảng mới xuất hiện sau khi refresh → đặt vào vùng trống và đánh dấu "mới"; bảng đã bị xóa → loại khỏi layout.
- **Ước lượng:** 0.5 d

### P11-T06 · Export & hiệu năng
- **Thực hiện:** export **SVG** (vector, nhúng font) và **PNG** (tỉ lệ 1×/2×, nền trong suốt tùy chọn) cho toàn bộ diagram hoặc vùng đang xem; ghi file qua Rust (dialog Save); đo hiệu năng 100/500/1.000 bảng, ghi kết quả vào `docs/perf/diagram.md`.
- **Ước lượng:** 1.5 d

---

# Phase 12 — Schema Transfer Wizard (≈ 9 d)

**Mục tiêu phase:** đáp ứng mục 4.5 theo D5: MySQL → MySQL (server/schema nguồn → server/schema đích), có so sánh, chọn đối tượng, tùy chọn chuyển dữ liệu.
**Điều kiện hoàn thành:** chuyển `sakila` và `qf_test` từ `mysql80` sang `mysql84` (qua SSH và trực tiếp), sau khi chuyển diff = 0 và checksum dữ liệu bằng nhau.

---

### P12-T01 · Luồng Wizard
- **Thực hiện:** các bước (dùng component `Wizard` của P2-T11):
  1. **Source**: chọn connection + schema.
  2. **Target**: chọn connection (có thể chính connection nguồn) + schema đích (có sẵn hoặc tạo mới, đổi tên schema được).
  3. **Compare**: chạy diff (P12-T03) → danh sách đối tượng trạng thái *Chỉ có ở nguồn* / *Khác nhau* / *Giống nhau* / *Chỉ có ở đích*.
  4. **Select objects**: checkbox theo loại (tables/views/procedures/functions/triggers/events), mặc định chọn *Chỉ có ở nguồn* + *Khác nhau*; với đối tượng *Chỉ có ở đích*: giữ lại (mặc định) hoặc drop (phải chọn tường minh).
  5. **Options**: cấu trúc / cấu trúc + dữ liệu; với bảng *Khác nhau*: ALTER để khớp (giữ dữ liệu) hoặc DROP & CREATE (mất dữ liệu — cảnh báo đỏ); strip DEFINER; charset/collation đích; batch size; FK checks off trong phiên; dừng khi lỗi / tiếp tục.
  6. **Review script**: xem toàn bộ DDL sẽ chạy (P12-T05), lưu thành file `.sql` được.
  7. **Execute**: progress + log (P12-T06).
  8. **Report** (P12-T07).
- **Ước lượng:** 1.5 d

### P12-T02 · Trích xuất & chuẩn hóa đối tượng
- **Thực hiện:** dựng model có cấu trúc từ `information_schema` (cột, index, FK, options) cho tables; với view/routine/trigger/event dùng `SHOW CREATE` rồi **chuẩn hóa** để so sánh: bỏ DEFINER (tùy chọn), bỏ `AUTO_INCREMENT=n`, chuẩn hóa khoảng trắng/quote/hoa thường keyword bằng lexer, bỏ tên schema trong thân khi đổi tên schema đích, chuẩn hóa charset/collation mặc định (ví dụ `utf8mb3` vs `utf8`; collation mặc định khác nhau giữa 8.0 và 8.4).
- **Ước lượng:** 1.5 d

### P12-T03 · Diff engine
- **Thực hiện:** so sánh theo model (tables: cột theo tên, thứ tự, kiểu, null, default, extra, comment; index; FK; options) và theo văn bản chuẩn hóa (đối tượng khác); kết quả `DiffItem { kind, name, status, changes[] }` hiển thị side-by-side (DDL nguồn vs đích, tô màu khác biệt); dùng lại ALTER generator của P4-T08 để sinh câu ALTER.
- **Tiêu chí chấp nhận:** ≥ 30 test case diff (thêm/xóa/đổi kiểu cột, đổi thứ tự, index, FK, options, view body).
- **Ước lượng:** 1.5 d

### P12-T04 · Sắp xếp theo phụ thuộc
- **Thực hiện:** đồ thị phụ thuộc: bảng ← FK (sắp topo; có vòng → tạo bảng trước, thêm FK sau bằng `ALTER TABLE … ADD CONSTRAINT`), view ← bảng/view (`VIEW_TABLE_USAGE` trên 8.0.13+, fallback phân tích token định danh trong thân view), routine/trigger sau bảng; thứ tự drop ngược lại.
- **Tiêu chí chấp nhận:** test với FK vòng, view lồng 3 cấp, view tham chiếu sang schema khác.
- **Ước lượng:** 1 d

### P12-T05 · Sinh script
- **Thực hiện:** tạo script hoàn chỉnh: header phiên (`SET SESSION foreign_key_checks=0` nếu chọn), `CREATE DATABASE` nếu cần, DDL theo thứ tự P12-T04, routine/trigger bọc `DELIMITER`, đánh dấu câu nguy hiểm (DROP); dùng chung writer với P8-T03.
- **Ước lượng:** 0.75 d

### P12-T06 · Thực thi & chuyển dữ liệu
- **Thực hiện:** job connection nguồn (snapshot nhất quán — P8-T02) và job connection đích (trên session của từng connection, kể cả qua SSH); chạy DDL; copy dữ liệu từng bảng: stream SELECT nguồn → multi-row INSERT theo lô (prepared) vào đích, commit theo lô; cột generated bị loại; tùy chọn "truncate bảng đích trước khi copy"; progress tổng = DDL + Σ dòng; hủy an toàn (dừng ở ranh giới lô, báo cáo phần đã chuyển); lỗi → dừng hoặc bỏ qua đối tượng theo tùy chọn. Lưu ý trong UI: DDL không rollback được → khuyến nghị backup đích (link tới Export).
- **Ước lượng:** 2 d

### P12-T07 · Báo cáo & kiểm thử
- **Thực hiện:** báo cáo: số đối tượng tạo/sửa/xóa, số dòng mỗi bảng (nguồn vs đích), thời gian, lỗi/cảnh báo; tùy chọn **Verify**: chạy diff lại (kỳ vọng 0 khác biệt) + `CHECKSUM TABLE` hai phía; export báo cáo ra Markdown/JSON. Integration test: 8.0 → 8.4, cùng server khác schema, qua SSH.
- **Ước lượng:** 0.75 d
