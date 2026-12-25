# ADR-0001: Chọn Tauri 2 làm Desktop Framework

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P0-T02` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Chọn desktop framework cho ứng dụng quản trị MySQL & SQL Editor chạy trên Windows 10/11 và các bản phân phối Linux phổ biến (Ubuntu, Debian, Fedora, Arch).
- **Phạm vi:** Toàn bộ shell desktop, IPC, bảo mật cửa sổ, truy cập hệ thống file, quản lý connection/streaming I/O và đóng gói phát hành.
- **Điều kiện & ràng buộc (hiệu năng, bảo mật, đa nền tảng, offline):**
  - Offline-first 100%, không telemetry, không phụ thuộc cloud.
  - Cold start nhanh, RAM idle thấp, xử lý import/export dữ liệu lớn (GB) và result grid hàng trăm nghìn dòng không giật lag.
  - Đóng gói gọn trên Windows (NSIS/portable) và Linux (`.deb`, `.rpm`, Arch `PKGBUILD`), không dùng AppImage.
- **Các trường hợp biên (edge cases):** WebView2 thiếu trên Windows cũ (cần offline/bootstrapper); sự khác biệt WebKitGTK trên Linux (Wayland/X11, HiDPI).

## 2. Các phương án xem xét (B2)

### Phương án A: Tauri 2 (Rust backend + WebView hệ thống + TypeScript UI)
- Mô tả ngắn gọn: Backend viết bằng Rust (memory-safe, đa luồng tokio, hiệu năng native), UI chạy trên WebView2 (Windows) / WebKitGTK (Linux), giao tiếp qua Tauri IPC & Channels.
- Ưu điểm: Binary nhỏ (~10–20 MB), RAM thấp, backend Rust xử lý streaming I/O & mật mã rất mạnh, capabilities model chặt chẽ.
- Nhược điểm: Phụ thuộc WebView hệ thống trên Linux (WebKitGTK cần test CSS/canvas kỹ).

### Phương án B: Electron (Node.js + Chromium nhúng)
- Mô tả ngắn gọn: Đóng gói cả Chromium và Node.js.
- Ưu điểm: Render UI đồng nhất tuyệt đối giữa Windows và Linux.
- Nhược điểm: Bundle nặng (>100 MB), RAM idle cao, xử lý CPU/streaming lớn kém hiệu quả hơn Rust trừ khi viết native addon C++/N-API.

### Phương án C: Native Rust UI (egui / iced / Slint)
- Mô tả ngắn gọn: Viết toàn bộ giao diện bằng GUI toolkit thuần Rust.
- Ưu điểm: Không dùng WebView, kích thước cực nhỏ.
- Nhược điểm: Hệ sinh thái widget phức tạp (rich SQL editor, virtualized grid, ER diagram pan/zoom, i18n RTL/IME) tốn công tự xây rất lớn so với web ecosystem.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A (Tauri 2) | Phương án B (Electron) | Phương án C (Native Rust UI) | Ghi chú |
|---|---|---|---|---|
| **Tính đúng đắn** | Cao | Cao | Trung bình | Web editor (CodeMirror 6) rất trưởng thành |
| **Tính khả thi** | Cao | Cao | Thấp | Tauri 2 tiết kiệm nhiều tháng công UI |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt (Rust core + WebView) | Trung bình (RAM cao) | Rất tốt | Import/export/diff chạy hoàn toàn ở Rust |
| **Bảo mật & quyền riêng tư** | Tốt (Capabilities + CSP) | Trung bình | Rất tốt | Tauri 2 mặc định chặn quyền tối đa |
| **Khả năng bảo trì** | Tốt (tách rạch ròi Rust/TS) | Tốt | Khó (ít thư viện UI) | IPC contract khóa bằng `ts-rs` |
| **Tác động tới module khác** | Định hình workspace `crates/*` + `src-tauri` + `ui` | Khác hoàn toàn | Không cần `ui` TS | Ảnh hưởng toàn repo |

## 4. Quyết định
Chọn **Phương án A (Tauri 2)** để kết hợp hiệu năng và an toàn bộ nhớ của Rust ở tầng DB/SSH/streaming với tốc độ phát triển UI hiện đại trên WebView.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Tổ chức repo thành Cargo workspace (`crates/*`, `src-tauri`) và frontend `ui/`.
- **Rủi ro & cách giảm thiểu:** Khác biệt render giữa WebView2 (Windows) và WebKitGTK (Linux) → kiểm thử smoke test và UI trên cả hai OS trong CI và trước mỗi milestone.
- **Kế hoạch kiểm chứng / benchmark:** Đo cold start, RAM idle và throughput streaming tại `P0-T07` và `P13`.
