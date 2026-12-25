# ADR-0004: Quản lý Secrets bằng OS Keyring và Fallback Encrypted Vault

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P1-T03` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Bảo vệ mật khẩu MySQL, mật khẩu SSH và passphrase SSH key; tuyệt đối không lưu plaintext trong SQLite, file config hay log.
- **Phạm vi:** `crates/qf-store` và tầng IPC/UI nhập mật khẩu.
- **Điều kiện & ràng buộc:**
  - Hoạt động trên Windows (Credential Manager) và Linux (Secret Service / GNOME Keyring / KWallet).
  - Một số môi trường Linux tối giản (WM thuần, headless/container không có Secret Service daemon) không có keyring khả dụng → cần cơ chế dự phòng an toàn.
  - Hỗ trợ chế độ "Luôn hỏi khi kết nối" (không lưu).

## 2. Các phương án xem xét (B2)

### Phương án A: OS Keyring (`keyring`) + Fallback Vault (`Argon2id` + `AES-256-GCM`)
- Mô tả ngắn gọn: Mặc định dùng OS keyring (`keyring` crate). Khi khởi động probe keyring: nếu lỗi (hoặc người dùng chọn trong Settings), chuyển sang file `secrets.vault` mã hóa bằng `AES-256-GCM` với khóa dẫn xuất từ master password qua `Argon2id` (m=64 MiB, t=3, p=1, salt 16 B, nonce 96-bit ngẫu nhiên mỗi lần ghi, `zeroize` khóa sau khi dùng).
- Ưu điểm: Trải nghiệm tốt nhất trên desktop chuẩn (không cần nhập master password mỗi lần mở), vẫn an toàn tuyệt đối khi thiếu keyring.
- Nhược điểm: Cần cài đặt và test cả 2 backend.

### Phương án B: Chỉ dùng Vault tự mã hóa
- Mô tả ngắn gọn: Bỏ qua OS keyring, luôn bắt người dùng đặt và nhập master password.
- Ưu điểm: Hành vi đồng nhất trên mọi OS.
- Nhược điểm: Bất tiện cho người dùng Windows/Ubuntu desktop vốn quen với Credential Manager/Keyring.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A | Phương án B | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao | Cao | Probe keyring rõ ràng lúc startup |
| **Tính khả thi** | Cao | Cao | Crate `keyring`, `argon2`, `aes-gcm`, `zeroize` ổn định |
| **Hiệu năng (CPU/RAM/I/O)** | Tốt | Tốt | Argon2id chỉ chạy khi unlock vault |
| **Bảo mật & quyền riêng tư** | Rất tốt | Rất tốt | Không bao giờ trả secret plaintext về UI sau khi lưu |
| **Khả năng bảo trì** | Tốt (ẩn sau trait `SecretBackend`) | Tốt | |
| **Tác động tới module khác** | `qf-store` cung cấp trait thống nhất cho `qf-db` / `src-tauri` | Tương tự | |

## 4. Quyết định
Chọn **Phương án A (OS Keyring + Fallback Encrypted Vault)** ẩn sau trait `SecretBackend`.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Triển khai `KeyringBackend` và `VaultBackend` trong `qf-store` ở `P1-T03`; không bao giờ đưa password vào `AppError.detail` hoặc log.
- **Rủi ro & cách giảm thiểu:** File vault bị sửa đổi hoặc sai master password → GCM auth tag fail trả về `Secret.BadMasterPassword`, không panic.
- **Kế hoạch kiểm chứng / benchmark:** Unit test vault round-trip/tamper + integration test keyring trên CI Windows & Linux (`dbus-run-session` + `gnome-keyring`).
