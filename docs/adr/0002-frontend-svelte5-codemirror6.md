# ADR-0002: Kiến trúc Frontend Svelte 5, CodeMirror 6 và Custom Virtualized Grid

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P0-T02`, `P5-T01`, `P6-*` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Chọn stack UI, SQL Editor và Result Grid cho QueryForge với mật độ thông tin compact, phản hồi tức thì, hỗ trợ multi-tab và kết quả truy vấn lớn.
- **Phạm vi:** Toàn bộ `ui/` (App Shell, Schema Navigator, SQL Editor, Result Grid, Output Panel, Wizards).
- **Điều kiện & ràng buộc:**
  - Chạy mượt trong WebView2 và WebKitGTK.
  - Không dùng `{@html}` với dữ liệu từ DB (chống XSS tuyệt đối).
  - Result Grid phải cuộn mượt với hàng chục/trăm nghìn dòng và nhiều cột.

## 2. Các phương án xem xét (B2)

### Phương án A: Svelte 5 + TypeScript + CodeMirror 6 + Custom Virtualized Grid
- Mô tả ngắn gọn: Dùng Svelte 5 (runes) biên dịch trực tiếp không Virtual DOM, CodeMirror 6 (`@codemirror/lang-sql`) cho SQL editor, và grid ảo hóa tự viết theo 2 chiều (row + column virtualization).
- Ưu điểm: Bundle nhỏ, reactivity mịn với Svelte 5 runes, CodeMirror 6 nhẹ và modular hơn Monaco, grid tự viết kiểm soát hoàn toàn copy/export/NULL badge/inline edit/keyboard nav.
- Nhược điểm: Tự bảo trì logic virtualization của grid.

### Phương án B: React + Monaco Editor + TanStack Table
- Mô tả ngắn gọn: Stack phổ biến trong hệ sinh thái React.
- Ưu điểm: Nhiều ví dụ tham khảo.
- Nhược điểm: Monaco nặng (bundle lớn, worker phức tạp trong WebView offline), overhead Virtual DOM khi cập nhật cell/progress liên tục.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A | Phương án B | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao | Cao | CodeMirror 6 có extension API sạch cho WASM parser |
| **Tính khả thi** | Cao | Cao | Svelte 5 + Vite build rất nhanh |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt | Trung bình | Svelte 5 + CM6 ít RAM hơn Monaco |
| **Bảo mật & quyền riêng tư** | Tốt | Tốt | Cả hai đều chạy offline |
| **Khả năng bảo trì** | Tốt | Tốt | `strict: true` + `svelte-check` |
| **Tác động tới module khác** | IPC `ts-rs` sinh type trực tiếp cho `ui/src/lib/ipc` | Tương tự | |

## 4. Quyết định
Chọn **Phương án A (Svelte 5 + TypeScript + CodeMirror 6 + Custom Virtualized Grid)** cùng `sql-formatter` (dialect `mysql`) cho formatting.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Cấu hình `ui/` với Vite `svelte-ts`, `pnpm`, ESLint, Prettier, `svelte-check`, Vitest.
- **Rủi ro & cách giảm thiểu:** Virtualized grid dễ có bug khi thay đổi độ rộng cột hoặc zoom → viết unit/component test kỹ cho viewport calculation ở P6.
- **Kế hoạch kiểm chứng / benchmark:** Đo FPS cuộn và RAM ở P6 và P13 với result set 100k dòng.
