# ADR-0003: Driver MySQL (`mysql_async`), SSH Tunnel (`russh`) & SessionManager

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P0-T05`, `P3-*`, `P5-T11` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Chọn thư viện kết nối MySQL (8.0, 8.4 LTS, MariaDB best-effort) và SSH tunnel thuần Rust, hỗ trợ TLS, hủy truy vấn an toàn (`KILL QUERY`), và streaming kết quả lớn.
- **Phạm vi:** `crates/qf-db`.
- **Điều kiện & ràng buộc:**
  - Không phụ thuộc `libmysqlclient` / OpenSSL C hệ thống khi đóng gói trên nhiều distro Linux nếu tránh được, hoặc kiểm soát chặt build cross-OS.
  - Hỗ trợ `caching_sha2_password` (có và không TLS), `mysql_native_password`.
  - Hủy truy vấn đang chạy qua `KILL QUERY <conn_id>` từ connection điều khiển riêng, không làm hỏng connection chính.

## 2. Các phương án xem xét (B2)

### Phương án A: `mysql_async` + `russh` (thuần Rust, tokio) + `SessionManager`
- Mô tả ngắn gọn: Dùng `mysql_async` trên runtime `tokio` và `russh` mở local TCP forwarder; `SessionManager` quản lý 1 SSH tunnel dùng chung, 1 control connection (metadata, `KILL QUERY`, `COUNT(*)`), connection riêng cho mỗi tab editor và connection riêng cho mỗi job import/export.
- Ưu điểm: Thuần Rust, async đồng bộ trên `tokio`, dễ kiểm soát `CancellationToken`, không cần C binding `libssh2` hay `libmysqlclient`.
- Nhược điểm: Cần spike kiểm chứng kỹ `caching_sha2_password` non-TLS, multi-result-set, và các định dạng key SSH thực tế.

### Phương án B: `sqlx` (mysql) + `ssh2` (libssh2 C binding)
- Mô tả ngắn gọn: Dùng `sqlx` cho query và `ssh2` (blocking, cần `libssh2`/`openssl` C).
- Ưu điểm: `sqlx` phổ biến cho web backend.
- Nhược điểm: `sqlx` tối ưu cho typed ORM/pool cố định hơn là dynamic admin tool (metadata/multi-result-set/streaming thô); `ssh2` blocking và phụ thuộc C toolchain.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A | Phương án B | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao | Trung bình | `mysql_async` hỗ trợ tốt streaming & multi-result-set |
| **Tính khả thi** | Cao | Trung bình | Cần spike ở `P0-T05` |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt (`query_iter` streaming) | Trung bình | Tránh load toàn bộ result vào RAM |
| **Bảo mật & quyền riêng tư** | Tốt (pure Rust, known_hosts) | Trung bình (C bindings) | Giảm rủi ro memory safety từ thư viện C |
| **Khả năng bảo trì** | Tốt | Trung bình | Tách rõ control/tab/job connection |
| **Tác động tới module khác** | Quyết định API của `qf-db` và `qf-transfer` | Tương tự | |

## 4. Quyết định
Chọn **Phương án A (`mysql_async` + `russh` + `SessionManager`)** và kiểm chứng toàn diện tại spike `P0-T05`.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Xây dựng spike `P0-T05` test đủ auth plugin, TLS, `KILL QUERY`, streaming 1M dòng, và SSH key (ed25519/RSA/passphrase).
- **Rủi ro & cách giảm thiểu:** Nếu `russh` gặp giới hạn với một định dạng key SSH cũ ở `P0-T05`, sẽ ghi nhận và đánh giá bổ sung parser hoặc chuyển `ssh2` kèm ADR mới.
- **Kế hoạch kiểm chứng / benchmark:** Chạy `P0-T05` trên Docker fixtures (`mysql80`, `mysql84`, `mariadb11`, `sshd`).
