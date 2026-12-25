# Phase 2 — UI Shell & Design System (≈ 11 d)

**Mục tiêu phase:** giao diện nhỏ gọn, hiện đại, tùy biến được (mục 2); bộ component nền tảng dùng cho mọi feature.
**Điều kiện hoàn thành:** đổi theme/skin/font/ngôn ngữ ngay lập tức (không reload); toàn bộ chuỗi UI đều qua i18n; tương phản chữ đạt WCAG AA trên mọi theme; layout dùng được ở 960×600.

---

### P2-T01 · Cứng hóa bảo mật WebView/Tauri
- **Mục tiêu:** app không thể tự tải tài nguyên từ Internet (mục 13.1).
- **Thực hiện:**
  1. CSP trong `tauri.conf.json`: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: asset:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; frame-src 'none'` (`unsafe-inline` cho style là do CodeMirror sinh style động — ghi vào ADR).
  2. Capabilities tối thiểu: chỉ `core:default` cần thiết + `dialog:allow-open/save`; **không** dùng plugin `http`, `shell`, `fs` (mọi thao tác file thực hiện trong Rust với đường dẫn người dùng đã chọn qua dialog).
  3. Bundle font/icon/hình nền vào trong app (không dùng Google Fonts/CDN).
  4. Release: tắt devtools; chặn `F5`, `Ctrl+R`, `Ctrl+Shift+R`, `Ctrl+P`, `Ctrl+Shift+I`, `F12`; chặn context menu mặc định của trình duyệt (thay bằng menu của app); chặn kéo-thả để điều hướng (drag-drop navigation).
  5. Không bật updater tự động.
- **Tiêu chí chấp nhận:** test E2E: nhấn F5 không reload; DevTools không mở được ở bản release; kiểm tra network log không có request ra ngoài.
- **Ước lượng:** 0.5 d

### P2-T02 · Design tokens (CSS variables)
- **Thực hiện:** 3 lớp token: *primitive* (bảng màu, khoảng cách theo thang 2/4/6/8/12/16/24, bán kính, shadow, độ dày đường viền) → *semantic* (`--bg-app`, `--bg-panel`, `--bg-elevated`, `--fg-default`, `--fg-muted`, `--border`, `--accent`, `--danger`, `--warning`, `--success`, `--selection`, `--grid-row-alt`, `--syntax-*`) → *component* (`--btn-h`, `--input-h`, `--tree-row-h`, `--grid-row-h`, `--tab-h`). Cỡ mặc định **compact**: chiều cao control 26 px, hàng tree/grid 22 px, chữ UI 13 px. Tất cả màu đi qua token, không hard-code.
- **File:** `ui/src/lib/themes/tokens.css`, `ui/src/lib/themes/*.ts`.
- **Tiêu chí chấp nhận:** lint rule (stylelint) cấm mã màu hex ngoài thư mục theme.
- **Ước lượng:** 1 d

### P2-T03 · Layout chính (App Shell)
- **Thực hiện:**
  1. Vùng: **Activity bar** dọc (Connections, Navigator, Diagram, Users, Import/Export, Settings) · **Sidebar** (Navigator) · **Editor area** (tab) · **Bottom panel** (Result / Output) · **Status bar** (connection, schema mặc định, row limit, task đang chạy, encoding).
  2. Splitter kéo được (sidebar, bottom panel), double-click để thu gọn/khôi phục; kích thước được lưu.
  3. Màn hình **Home** khi chưa có kết nối: danh sách connection dạng tile, theo folder (P3).
  4. Lưu vị trí, kích thước, trạng thái maximize của cửa sổ và layout panel vào settings.
- **Tiêu chí chấp nhận:** kéo splitter mượt, không layout thrash (≥ 55 fps); khôi phục đúng layout sau khi khởi động lại.
- **Ước lượng:** 1.5 d

### P2-T04 · Hệ thống Theme
- **Thực hiện:** 6 theme built-in: **QueryForge Dark** (mặc định đề xuất), **QueryForge Light**, **Midnight**, **Solarized Light**, **Solarized Dark**, **High Contrast**. Mỗi theme định nghĩa semantic + syntax token (keyword, identifier, string, number, comment, operator, function, variable) dùng cho CodeMirror; đặt `data-theme` trên `<html>`; tùy chọn "Theo hệ điều hành" (`prefers-color-scheme`). Theme ở dạng JSON → cho phép import/export theme tùy chỉnh (validate schema).
- **Tiêu chí chấp nhận:** script kiểm tra tương phản tự động: chữ thường ≥ 4.5:1, chữ phụ ≥ 3:1 trên mọi theme; đổi theme < 50 ms.
- **Ước lượng:** 1 d

### P2-T05 · Font chữ & cỡ chữ
- **Thực hiện:** bundle font UI **Inter**, font code **JetBrains Mono**, **Fira Code**, **Cascadia Mono** (kiểm tra license OFL trước khi bundle); cho phép nhập tên font hệ thống bất kỳ (fallback chain). Cỡ chữ UI 11–16 px, editor/grid 10–24 px; bật/tắt ligature; `Ctrl +` / `Ctrl -` / `Ctrl 0` để zoom editor. Chỉ dùng định dạng `woff2`, tải font lười (lazy).
- **Tiêu chí chấp nhận:** đổi font áp dụng ngay cho editor, grid, tree; chữ tiếng Việt có dấu hiển thị đúng ở mọi font bundle.
- **Ước lượng:** 0.5 d

### P2-T06 · Skin (mật độ, accent, bo góc)
- **Thực hiện:** "Skin" = tổ hợp **Density** (Compact / Default / Comfortable — thay đổi token component), **Accent color** (8 màu cố định + màu tùy chọn, tự tính màu chữ tương phản), **Corner style** (Sharp / Rounded), **Background** (P2-T09). Có 4 preset: *Compact Pro*, *Balanced*, *Comfort*, *Focus* (ẩn bớt chrome).
- **Tiêu chí chấp nhận:** preview trực tiếp trong Settings; Compact cho ≥ 30 hàng grid hiển thị trên màn hình 1080p ở layout mặc định.
- **Ước lượng:** 0.5 d

### P2-T07 · Biểu tượng ứng dụng (App icon)
- **Thực hiện:** thiết kế logo QueryForge (ý tưởng: khối database + tia lửa/búa rèn "Forge"); bản master SVG + PNG 1024; sinh đủ kích thước bằng `cargo tauri icon` (ICO cho Windows 16–256, PNG 32/64/128/256/512 cho Linux, hicolor); kiểm tra độ rõ ở 16 px; phiên bản đơn sắc cho tray (nếu dùng).
- **Tiêu chí chấp nhận:** icon hiển thị rõ ở taskbar Windows, GNOME dock, KDE, Cinnamon (Mint), Zorin.
- **Ước lượng:** 1 d

### P2-T08 · Bộ icon thống nhất
- **Thực hiện:** ~90 icon SVG, lưới 16 px, nét 1.5 px, đầu nét tròn, `currentColor`. Nhóm: DB object (server, connection, folder, schema, table, view, procedure, function, column, PK, FK, index, unique, trigger, event, user, role), hành động (execute, execute-current, stop, format, save, open, explain, export, import, refresh, filter, pin, unpin, null, commit, rollback, apply, revert, diagram, transfer...), trạng thái (success, error, warning, info, loading). Đóng gói thành **SVG sprite** + component `<Icon name size />` có type-safe `IconName`. Phương án nguồn: theo Open Question 5.
- **Tiêu chí chấp nhận:** trang "icon gallery" (chỉ ở bản dev) để review; đọc rõ ở 16 px trên mọi theme.
- **Ước lượng:** 1.5 d

### P2-T09 · Background riêng
- **Thực hiện:** 4–6 hình nền built-in nhẹ (SVG/WebP ≤ 200 KB, họa tiết hình học tối giản, phối màu theo theme) cho Home và vùng editor trống; tùy chọn ảnh tùy chỉnh (copy vào thư mục app), opacity 0–30 %, blur; tắt mặc định trong vùng editor để không giảm khả năng đọc.
- **Tiêu chí chấp nhận:** không làm tăng thời gian khởi động > 50 ms; chữ trên nền vẫn đạt tương phản AA.
- **Ước lượng:** 0.5 d

### P2-T10 · Đa ngôn ngữ (i18n) EN mặc định / VI
- **Thực hiện:**
  1. Từ điển kiểu cây `ui/src/lib/i18n/en.ts` (nguồn chuẩn) và `vi.ts` có type `typeof en` → thiếu key là lỗi biên dịch.
  2. Store `locale` + hàm `t(key, params)` có nội suy và số nhiều; format số/ngày theo locale (`Intl`) — ví dụ "9,267" (en) / "9.267" (vi).
  3. Dịch mã lỗi `AppError` (P1-T01) và nội dung hướng dẫn (P10).
  4. Chuyển ngôn ngữ ngay lập tức; native menu/dialog (Tauri) cập nhật theo.
  5. Quy ước: thuật ngữ kỹ thuật SQL (SELECT, Schema, Stored Procedure) giữ nguyên tiếng Anh trong bản VI.
- **Tiêu chí chấp nhận:** test: hai từ điển có cùng tập key; lint cấm chuỗi hiển thị hard-code trong file `.svelte` (rule tùy chỉnh).
- **Ước lượng:** 1 d

### P2-T11 · Thư viện component nền tảng
- **Thực hiện:** `Button`, `IconButton`, `Input`, `NumberInput`, `PasswordInput`, `Select`, `Combobox`, `Checkbox`, `Radio`, `Switch`, `Tabs`, `Dialog` (modal, focus trap, Esc), `Wizard` (nhiều bước, dùng cho P8/P12), `ContextMenu` (lồng nhau, điều khiển bằng bàn phím, có icon và phím tắt), `Tooltip`, `Toast`, `ProgressBar` (xác định/không xác định), `VirtualList`, `Tree` (virtualized, lazy children), `SplitPane`, `EmptyState`, `ConfirmDialog` (mức nguy hiểm). Hỗ trợ đầy đủ bàn phím & ARIA.
- **Tiêu chí chấp nhận:** unit test (Vitest + Testing Library) cho từng component; Tree 50k node cuộn mượt.
- **Ước lượng:** 2 d

### P2-T12 · Hộp thoại Settings
- **Thực hiện:** các nhóm *General* (ngôn ngữ, khôi phục phiên), *Appearance* (theme, skin, background, font, cỡ chữ), *Editor* (tab size, wrap, line numbers, autocomplete bật/tắt, uppercase keyword), *Query* (row limit mặc định, stop on error, auto count total, timeout count), *Result Grid* (**hiển thị số thứ tự dòng** — mục 7.1, hiển thị NULL, định dạng ngày), *Security* (backend secret, đổi master password, xóa mọi secret), *Shortcuts* (xem danh sách). Có ô tìm kiếm trong Settings; Reset về mặc định cho từng nhóm.
- **Tiêu chí chấp nhận:** mọi thay đổi áp dụng tức thì và được lưu lại.
- **Ước lượng:** 1 d

### P2-T13 · Registry phím tắt & command palette
- **Thực hiện:** registry trung tâm `commandId → handler, keybinding, when(context)`; giải quyết xung đột theo ngữ cảnh (editor / grid / tree); `Ctrl+Shift+P` mở command palette; trang Shortcuts trong Settings đọc từ registry. (Cho phép đổi phím tắt — backlog.)
- **Tiêu chí chấp nhận:** không có phím tắt trùng trong cùng ngữ cảnh (test tự động).
- **Ước lượng:** 0.5 d
