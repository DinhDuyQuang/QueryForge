# ADR-0006: Streaming Engine tự viết cho Import/Export & Schema Transfer

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P8-*`, `P12-*` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Cung cấp Import/Export (SQL, CSV, JSON) và Schema Transfer (MySQL → MySQL) ổn định với dữ liệu lớn (GB), tiến trình chính xác và có thể hủy giữa chừng.
- **Phạm vi:** `crates/qf-transfer`, `crates/qf-sql`.
- **Điều kiện & ràng buộc:**
  - Không bắt buộc người dùng cài `mysqldump` hay `mysql` CLI bên ngoài (tránh lỗi lệch phiên bản/PATH trên Windows & Linux).
  - Export nhất quán dữ liệu bằng snapshot (`START TRANSACTION WITH CONSISTENT SNAPSHOT` trên connection job riêng, không dùng `LOCK TABLES`).
  - RAM ổn định ở mức thấp khi streaming file lớn.

## 2. Các phương án xem xét (B2)

### Phương án A: Custom Rust Streaming Engine (`qf-transfer` + `qf-sql`)
- Mô tả ngắn gọn: Dùng `qf-db` (`mysql_async` streaming) đọc/ghi theo chunk trên dedicated job connection, kết hợp `qf-sql` streaming splitter cho import SQL và serializer cho CSV/JSON.
- Ưu điểm: Zero external binary dependency, kiểm soát 100% progress/cancel (`CancellationToken`), hỗ trợ strip `DEFINER`, chọn đối tượng linh hoạt (Triggers, Events, Routines), không lock bảng toàn cục.
- Nhược điểm: Tự triển khai và test kỹ edge cases của DDL/kiểu dữ liệu MySQL (BLOB, BIT, GEOMETRY, generated columns, FK order).

### Phương án B: Gọi process `mysqldump` / `mysql` CLI
- Mô tả ngắn gọn: Spawn binary ngoài.
- Ưu điểm: Nhanh triển khai ban đầu.
- Nhược điểm: Phải bundle hoặc yêu cầu user cài CLI, parse progress/error từ stderr không ổn định, khó hủy sạch, vi phạm trải nghiệm out-of-the-box đa nền tảng.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A (Custom Rust) | Phương án B (CLI wrapper) | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao (cần test suite kỹ) | Cao | |
| **Tính khả thi** | Cao | Trung bình (phân phối binary khó) | |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt (streaming zero-copy/chunk) | Tốt | |
| **Bảo mật & quyền riêng tư** | Tốt (không truyền pass qua CLI args/env) | Kém hơn | |
| **Khả năng bảo trì** | Tốt (thuần Rust, unit test đầy đủ) | Phụ thuộc version CLI | |
| **Tác động tới module khác** | Dùng chung `qf-sql` và `SessionManager` job conn | Rời rạc | |

## 4. Quyết định
Chọn **Phương án A (Custom Rust Streaming Engine)** trong `qf-transfer`.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Xây dựng `qf-sql` streaming splitter (`P1-T08`), `qf-transfer` export/import (`P8`), schema diff & transfer (`P12`).
- **Rủi ro & cách giảm thiểu:** Edge case kiểu dữ liệu đặc biệt khi dump/restore → test round-trip toàn bộ bảng `qf_test` (mọi kiểu dữ liệu, FK vòng, generated column, trigger/event) trên MySQL 8.0 & 8.4.
- **Kế hoạch kiểm chứng / benchmark:** Benchmark 1 GB dataset so với mốc `mysqldump`/`mysql` tại `P0-T07` và `P8`/`P13`.
