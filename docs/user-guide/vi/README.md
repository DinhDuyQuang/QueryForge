# Hướng dẫn sử dụng QueryForge (Tiếng Việt) (`P13-T08`)

## 1. Cài đặt & Bản Portable
- **Windows**: Chạy bộ cài NSIS `.exe` (hỗ trợ chọn ngôn ngữ EN/VI, tùy chọn gắn đuôi `.sql`) hoặc giải nén bản Portable `.zip` (có tệp `portable.flag` cạnh `queryforge.exe`, lưu dữ liệu tại `./data/`).
- **Debian / Ubuntu / Mint / Zorin**: `sudo apt install ./queryforge_0.1.0_amd64.deb`
- **Fedora**: `sudo dnf install ./queryforge-0.1.0-1.x86_64.rpm`
- **Arch Linux**: Cài qua `makepkg -si` với `packaging/arch/PKGBUILD`.

## 2. Kết nối (TCP, TLS, SSH Tunnel)
- Tổ chức thư mục (tối đa 5 cấp) và các kết nối ngay tại màn hình **Trang chủ** (`Kết nối MySQL`).
- Hỗ trợ `TCP/IP`, `TLS/SSL` (`Disabled`, `Preferred`, `Required`, `VerifyCA`, `VerifyIdentity`), và `SSH Tunnel` thuần Rust với kiểm tra host key TOFU.
- Dùng **Test Connection** để chẩn đoán từng bước (SSH -> Tunnel -> TCP -> TLS -> Auth -> Metadata).
- Khi kết nối thành công, ứng dụng mở **Workspace kết nối**, tích hợp mục **Quản trị kết nối** (`Trình soạn SQL`, `Người dùng & Quyền`, `Database Diagram`, `Schema Transfer`) cùng cây phân cấp **Schemas** ngay trong sidebar trái.

## 3. SQL Editor, Thực thi & Bảng kết quả
- **Phím tắt**: `Ctrl+F5` (Chạy toàn bộ/vùng chọn), `Ctrl+Enter` (Chạy câu tại con trỏ), `Ctrl+Shift+F5` (Dừng truy vấn), `Ctrl+Shift+F` (Định dạng SQL), `Ctrl+B` (Ẩn/hiện Sidebar), `Ctrl+Shift+P` (Command Palette).
- **Gợi ý thông minh**: Tự động gợi ý bảng, view, cột và routine theo Schema đang chọn.
- **Result Grid**: Cuộn ảo hóa, `Shift+Click` sắp xếp nhiều cột, phân trang từ server, sửa trực tiếp ô dữ liệu với kiểm tra xung đột khi Apply, Value Editor (Text/JSON/Hex), và export nhanh CSV/JSON/SQL.

## 4. Schema, Users, Explain, Hướng dẫn SQL, Diagram & Schema Transfer
- **Schema Navigator**: Xem và chỉnh sửa Schema, Table, View, Procedure, Function, Trigger, Event qua **Review SQL**. Stored Procedure, Function và View được mở trong **tab SQL Editor riêng** có nút **Apply**.
- **Menu Hướng dẫn SQL**: Mở từ thanh Activity Bar bên trái để xem **Thứ tự thực thi câu lệnh SQL (`1. FROM` → `9. LIMIT`)**, cấu trúc chuẩn câu lệnh Query và tra cứu ví dụ EN/VI offline.
- **Import / Export**: Export streaming theo MVCC snapshot (SQL/CSV/JSON/NDJSON + `.gz`) và Import kèm preview 100 dòng, `*.errors.csv`.
- **Người dùng & Phân quyền**: Quản lý tài khoản, giới hạn tài nguyên, vai trò quản trị, quyền Schema/Bảng/Cột và MySQL 8 Roles (mật khẩu luôn che thành `'***'`).
- **Phân tích hiệu năng & SQL Guide**: `EXPLAIN FORMAT=JSON/TREE/ANALYZE` (DML tự động bọc `START TRANSACTION` + `ROLLBACK`), bộ 17 luật offline, gợi ý index, và tài liệu SQL Guide EN/VI offline.
- **Database Diagram**: Sơ đồ ER read-only với ELK auto-layout trong Web Worker, lưu nhiều layout, xuất SVG/PNG.
- **Schema Transfer**: Wizard 8 bước so sánh MySQL → MySQL, sắp xếp DDL theo phụ thuộc, copy dữ liệu theo lô, kiểm chứng bằng `CHECKSUM TABLE`.

## 5. Lưu trữ dữ liệu & Bảo mật
- Dữ liệu (`queryforge.db`) và log nằm tại `%APPDATA%\io.queryforge.app` (Windows), `~/.local/share/io.queryforge.app` (Linux), hoặc `./data/` ở chế độ Portable.
- Mật khẩu được lưu an toàn trong OS Keyring hoặc Vault mã hóa AES-256-GCM + Argon2id; có thể xóa bất cứ lúc nào bằng **Clear Secrets**.
