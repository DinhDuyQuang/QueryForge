# ADR-0008: Đóng gói phát hành, `[profile.release]` và Cửa sổ OS Title Bar

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P0-T01`, `P0-T02`, `P14-*` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Chốt chiến lược đóng gói đa nền tảng, cấu hình biên dịch release, và kiểu cửa sổ mặc định của Tauri.
- **Phạm vi:** Root `Cargo.toml`, `src-tauri/tauri.conf.json`, pipeline đóng gói P14.
- **Điều kiện & ràng buộc:**
  - Windows: NSIS `.exe` + portable `.zip` (có xử lý WebView2 bootstrapper/offline).
  - Linux: `.deb`, `.rpm`, Arch `PKGBUILD` + `.pkg.tar.zst`; **không dùng AppImage**.
  - Kích thước binary gọn, khởi động nhanh, ổn định trên X11/Wayland.

## 2. Các phương án xem xét (B2)

### Phương án A: Release tối ưu (`lto = "thin"`, `panic = "abort"`, `strip = true`) + OS Title Bar (`decorations: true`) + Native packages (`.exe`, `.zip`, `.deb`, `.rpm`, `PKGBUILD`)
- Mô tả ngắn gọn: Dùng `[profile.release]` với `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"` để giảm kích thước binary; giữ `decorations: true` cho cửa sổ để tương thích ổn định mọi WM/DE trên Linux.
- Ưu điểm: Binary nhỏ, ổn định trên Linux (Wayland/X11/GNOME/KDE/i3), cài đặt chuẩn hệ thống gói từng distro.
- Nhược điểm: `panic = "abort"` không unwind stack để catch_unwind trên panic bất ngờ (tuy nhiên trong `TaskManager`, task spawn trên tokio vẫn cần xử lý cẩn thận; panic không mong muốn sẽ thoát tiến trình thay vì để lại state hỏng).

### Phương án B: `panic = "unwind"` + Custom frameless titlebar (`decorations: false`) + AppImage
- Mô tả ngắn gọn: Tự vẽ titlebar, giữ unwind table và phát hành AppImage.
- Ưu điểm: Giao diện titlebar đồng nhất.
- Nhược điểm: `decorations: false` hay lỗi resize/snap/shadow trên Linux Wayland; AppImage gặp nhiều vấn đề FUSE/WebKitGTK trên các distro mới; unwind table tăng kích thước binary.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A | Phương án B | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao | Trung bình (bug WM Linux) | |
| **Tính khả thi** | Cao | Trung bình | |
| **Hiệu năng (CPU/RAM/I/O)** | Tốt (binary gọn hơn) | Kém hơn nhẹ | |
| **Bảo mật & quyền riêng tư** | Tốt | Tốt | |
| **Khả năng bảo trì** | Dễ hơn (không phải tự xử lý drag/snap) | Tốn công | |
| **Tác động tới module khác** | Ảnh hưởng `Cargo.toml`, `tauri.conf.json`, CI release | Tương tự | |

## 4. Quyết định
Chọn **Phương án A**. Lưu ý hệ quả của `panic = "abort"`: code production cấm `unwrap()`/`expect()` (đã bật lint `clippy::unwrap_used = "warn"` và `expect_used = "warn"`), mọi lỗi phải trả về `Result<_, AppError>`.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Cấu hình `Cargo.toml`, `tauri.conf.json` (`decorations: true`), và các target đóng gói ở P14.
- **Rủi ro & cách giảm thiểu:** Với `panic = "abort"`, nếu xảy ra panic sẽ không có log chi tiết nếu không cài panic hook → có thể cài `std::panic::set_hook` ghi thông điệp lỗi (đã redact) vào log file trước khi abort.
- **Kế hoạch kiểm chứng / benchmark:** Smoke test cài đặt và chạy trên Windows 11, Ubuntu, Fedora, Arch tại P14.
