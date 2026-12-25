# ADR-0005: Lưu trữ cấu hình cục bộ bằng SQLite (`rusqlite`)

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P1-T02` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Lưu trữ bền vững danh sách connections, folders, settings, editor tabs, known_hosts và diagram layouts.
- **Phạm vi:** `crates/qf-store`.
- **Điều kiện & ràng buộc:**
  - Offline 100%, không cần cài database server riêng cho app.
  - Có ACID transaction và schema migration an toàn khi nâng cấp phiên bản app.
  - Quyền file chặt trên Linux (`0700` thư mục, `0600` file DB).

## 2. Các phương án xem xét (B2)

### Phương án A: SQLite (`rusqlite` bundled + `rusqlite_migration`) với `Mutex<Connection>` qua `spawn_blocking`
- Mô tả ngắn gọn: Nhúng SQLite qua `rusqlite` (`bundled`), bật `WAL` + `foreign_keys=ON` + `busy_timeout=3000`, quản lý migration tuần tự bằng `rusqlite_migration`, backup tự động trước khi migrate.
- Ưu điểm: ACID đầy đủ, không phụ thuộc `libsqlite3` hệ thống, truy vấn/cập nhật tab & settings cực nhanh, đơn giản với 1 `Mutex<Connection>` cho desktop app 1 người dùng.
- Nhược điểm: Đồng bộ (`spawn_blocking` khi gọi từ tokio).

### Phương án B: File JSON / TOML rời rạc trên đĩa
- Mô tả ngắn gọn: Ghi các file cấu hình JSON.
- Ưu điểm: Đọc trực tiếp bằng mắt.
- Nhược điểm: Dễ hỏng file khi crash giữa chừng (không ACID), không có quan hệ FK (folder → connection), khó migrate khi schema phức tạp dần.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A (SQLite) | Phương án B (JSON/TOML) | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Rất cao (ACID + FK) | Thấp hơn khi ghi đồng thời | |
| **Tính khả thi** | Cao | Cao | |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt (WAL) | Giảm khi lịch sử/tab nhiều | |
| **Bảo mật & quyền riêng tư** | Tốt (0600, không chứa secret) | Tương tự | |
| **Khả năng bảo trì** | Tốt (migration có version) | Khó migrate | |
| **Tác động tới module khác** | Cô lập trong `qf-store` | Tương tự | |

## 4. Quyết định
Chọn **Phương án A (`rusqlite` bundled + `rusqlite_migration` + `Mutex<Connection>` qua `spawn_blocking`)**.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Triển khai `qf-store` ở `P1-T02` với auto-backup `queryforge.db.bak-<ver>` trước mỗi migration.
- **Rủi ro & cách giảm thiểu:** File DB bị corrupt → bắt lỗi rõ ràng và gợi ý khôi phục từ bản backup gần nhất.
- **Kế hoạch kiểm chứng / benchmark:** Unit test in-memory DB, test migration từ DB rỗng/cũ, test permission `0600` trên Linux.
