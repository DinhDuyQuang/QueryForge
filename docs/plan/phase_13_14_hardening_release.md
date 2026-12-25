# Phase 13 — Hardening: hiệu năng, bảo mật, chất lượng (≈ 10 d)

**Mục tiêu phase:** chứng minh bằng số liệu & kiểm thử các tiêu chí mục 13 và 16; chuyển mọi tuyên bố thành bằng chứng kiểm chứng được.
**Điều kiện hoàn thành:** K1–K13 đạt hoặc có ADR giải thích + kế hoạch xử lý; không còn lỗi mức Critical/High; regression suite xanh trên Windows + Linux.

---

### P13-T01 · Profiling & tối ưu theo KPI
- **Thực hiện:** đo lại K2–K8 trên Windows & Linux (WebKitGTK): `cargo flamegraph`/`samply` cho Rust; Performance panel (bản dev) cho UI; kiểm tra bundle UI (`rollup-plugin-visualizer`, mục tiêu JS ban đầu ≤ 500 KB gzip, lazy-load Diagram/Explain/Guide/Users); loại bỏ dependency không dùng (`cargo machete`, `knip`); tối ưu theo kết quả đo (không tối ưu khi chưa có số liệu).
- **Tiêu chí chấp nhận:** báo cáo `docs/perf/report-1.0.md` có bảng KPI trước/sau.
- **Ước lượng:** 2 d

### P13-T02 · Stress test dữ liệu lớn
- **Thực hiện:** kết quả 1M dòng (Don't Limit) → cơ chế giới hạn bộ nhớ ResultStore hoạt động, UI không treo; cột TEXT/BLOB 16 MB; 50 tab mở; 10 session đồng thời; schema 5.000 bảng (navigator, autocomplete, diagram); chạy 8 giờ liên tục (soak test tự động: query lặp, đóng/mở tab) → RAM không tăng liên tục (không rò rỉ).
- **Ước lượng:** 1.5 d

### P13-T03 · Kiểm thử an toàn thao tác (mục 16)
- **Thực hiện:** bộ test tích hợp tổng hợp: Stop query (SELECT, UPDATE trong transaction, ALTER, CALL nhiều result) → trạng thái DB đúng như kỳ vọng; import/export/transfer đồng thời với workload ghi ở tab khác → không deadlock do app gây ra, không thay đổi biến GLOBAL, không còn transaction mở sau khi hủy; mất mạng giữa chừng (tắt container/tunnel) → app báo lỗi rõ, không crash, không mất nội dung editor.
- **Ước lượng:** 1.5 d

### P13-T04 · Review bảo mật
- **Thực hiện:** threat model (STRIDE) ngắn cho: lưu trữ secret, IPC (UI bị XSS do dữ liệu từ DB → render dữ liệu cell/tên đối tượng luôn dạng text, **không bao giờ `{@html}`** với dữ liệu DB; lint rule cấm), SSH host key, TLS, file import (zip bomb với `.gz` → giới hạn tỉ lệ nén/kích thước), đường dẫn file (chỉ dùng đường dẫn từ dialog), SQL injection trong SQL do app sinh ra (mọi định danh qua `quote_ident`, giá trị qua parameter/escape — test fuzz); `cargo deny`/`cargo audit`/`pnpm audit` sạch; kiểm tra CSP & capabilities lần cuối.
- **Tiêu chí chấp nhận:** tài liệu `docs/security/threat-model.md`; mọi phát hiện High đã được sửa.
- **Ước lượng:** 1.5 d

### P13-T05 · Kiểm chứng offline & không lộ dữ liệu (K12, K13)
- **Thực hiện:** chạy bộ E2E trong môi trường chặn mọi egress trừ fixtures (Linux network namespace/iptables, Windows firewall rule) và ghi log kết nối (`ss`/`netstat` định kỳ hoặc pcap) → kiểm tra chỉ có kết nối tới host DB/SSH đã cấu hình; quét toàn bộ thư mục dữ liệu/log/config của app tìm các password/passphrase test → kỳ vọng 0 kết quả.
- **Ước lượng:** 1 d

### P13-T06 · Regression suite & E2E
- **Thực hiện:** E2E bằng **WebdriverIO + `tauri-driver`** (hỗ trợ Windows & Linux) cho các luồng chính: tạo connection (TCP/SSH) → duyệt schema → chạy query → phân trang/sort → sửa cell & apply → stop query → export/import → diagram → transfer → khôi phục phiên; chạy trong CI (Linux với `xvfb`, Windows runner); gắn nhãn test theo module để chạy regression có chọn lọc khi module bị thay đổi (mục 14.3); báo cáo coverage Rust (`cargo llvm-cov`) và UI (Vitest).
- **Tiêu chí chấp nhận:** coverage `qf-sql` ≥ 90 %, `qf-core/qf-store/qf-db/qf-transfer` ≥ 75 %, UI logic ≥ 70 %; E2E xanh 3 lần liên tiếp (không flaky).
- **Ước lượng:** 1.5 d

### P13-T07 · Rà soát i18n, UX & accessibility
- **Thực hiện:** rà toàn bộ bản dịch VI (thuật ngữ nhất quán, không cắt chữ trong layout compact); kiểm tra bàn phím toàn app (không có bẫy focus), ARIA cho tree/grid/menu, tương phản trên mọi theme; review UX "phiên làm việc dài": theme tối không chói, mật độ thông tin, không có animation thừa (tôn trọng `prefers-reduced-motion`).
- **Ước lượng:** 0.5 d

### P13-T08 · Tài liệu người dùng
- **Thực hiện:** `docs/user-guide/{en,vi}/`: cài đặt từng OS, tạo kết nối (kèm khắc phục lỗi), editor & phím tắt, kết quả & chỉnh sửa, import/export, users, explain, diagram, transfer, lưu trữ dữ liệu & bảo mật (dữ liệu nằm ở đâu, cách xóa); trang Help → About (phiên bản, license bên thứ ba — sinh bằng `cargo about` + `license-checker`).
- **Ước lượng:** 0.5 d

---

# Phase 14 — Đóng gói & phát hành (≈ 7 d)

**Mục tiêu phase:** mục 1.3 & tiêu chí nghiệm thu đầu tiên của mục 16 — cài đặt theo cách thông thường trên 7 nền tảng, **không AppImage**.

---

### P14-T01 · Cấu hình bundle & phiên bản
- **Thực hiện:** `tauri.conf.json > bundle.targets = ["nsis", "deb", "rpm"]` (không có `appimage`); metadata: publisher, copyright, category `Development`, short/long description, license; một nguồn phiên bản duy nhất (workspace `version`) đồng bộ sang `package.json`/`tauri.conf.json` bằng script; About dialog hiển thị version + commit hash.
- **Ước lượng:** 0.25 d

### P14-T02 · Windows NSIS installer `.exe`
- **Thực hiện:** cài theo user (mặc định, không cần quyền admin) hoặc toàn máy (tùy chọn); chọn ngôn ngữ installer EN/VI; Start Menu shortcut, desktop shortcut tùy chọn; liên kết đuôi `.sql` (tùy chọn, có checkbox); uninstaller có trong "Apps & features", tùy chọn giữ hoặc xóa dữ liệu người dùng; chế độ WebView2 theo Open Question 1 (`embedBootstrapper` + biến thể `offlineInstaller`); ký số bằng `signtool` nếu có chứng chỉ (bước CI tùy chọn qua secret).
- **Tiêu chí chấp nhận:** cài/gỡ sạch trên Windows 10 22H2 & Windows 11 (VM sạch); K1.
- **Ước lượng:** 1 d

### P14-T03 · Bản portable Windows
- **Thực hiện:** `.zip` chứa `QueryForge.exe` + file đánh dấu `portable.flag` → khi có file này, dữ liệu lưu ở thư mục `data/` bên cạnh exe thay vì `%APPDATA%`; yêu cầu máy có WebView2 (ghi rõ trong README).
- **Ước lượng:** 0.5 d

### P14-T04 · Gói `.deb` (Ubuntu, Zorin OS, Linux Mint, Debian)
- **Thực hiện:** dependencies `libwebkit2gtk-4.1-0`, `libgtk-3-0`, (và phụ thuộc runtime khác do bundler sinh ra — kiểm tra bằng `dpkg-shlibdeps`); recommends `gnome-keyring | kwalletmanager` (Secret Service); file `.desktop`, icon hicolor, AppStream metainfo; kiến trúc amd64 (arm64: backlog). Build trên Ubuntu 22.04 để tương thích glibc với Debian 12/Mint 21/Zorin 17.
- **Tiêu chí chấp nhận:** `sudo apt install ./queryforge_x.y.z_amd64.deb` thành công, app xuất hiện trong menu, `apt remove` gỡ sạch — trên Ubuntu 22.04 & 24.04, Debian 12, Mint 21/22, Zorin 17.
- **Ước lượng:** 1 d

### P14-T05 · Gói `.rpm` (Fedora)
- **Thực hiện:** Tauri bundler `rpm`; requires `webkit2gtk4.1`, `gtk3`; kiểm tra bằng `rpmlint`; cài bằng `sudo dnf install ./queryforge-x.y.z.x86_64.rpm`.
- **Tiêu chí chấp nhận:** cài/chạy/gỡ trên Fedora 40 và bản Fedora hiện hành (container + VM GNOME).
- **Ước lượng:** 0.75 d

### P14-T06 · Arch Linux: PKGBUILD + `.pkg.tar.zst`
- **Thực hiện:** `packaging/arch/PKGBUILD` (biến thể `queryforge-bin` repack từ binary đã build, kèm biến thể build từ source để có thể đưa lên AUR); `depends=(webkit2gtk-4.1 gtk3 libsecret)`; `optdepends=('gnome-keyring: lưu mật khẩu qua Secret Service')`; build trong container `archlinux:latest` bằng `makepkg` (user không phải root) → `.pkg.tar.zst`; `namcap` kiểm tra; cài bằng `sudo pacman -U`.
- **Tiêu chí chấp nhận:** cài/chạy/gỡ trên Arch (VM có desktop).
- **Ước lượng:** 1 d

### P14-T07 · Tích hợp desktop Linux
- **Thực hiện:** `.desktop` (`Categories=Development;Database;`, `MimeType=application/sql;`, `StartupWMClass` đúng để dock nhóm cửa sổ chính xác), icon hicolor nhiều kích thước + scalable SVG, AppStream `io.queryforge.app.metainfo.xml` (validate bằng `appstreamcli validate`), mở file `.sql` từ file manager → mở tab mới (single-instance: dùng plugin single-instance hoặc IPC qua socket cục bộ — ADR).
- **Ước lượng:** 0.75 d

### P14-T08 · Workflow phát hành
- **Thực hiện:** `release.yml` chạy khi push tag `v*`: build matrix (Windows → NSIS + portable; Ubuntu 22.04 → deb + rpm; container Arch → pkg.tar.zst); sinh `SHA256SUMS` (+ chữ ký GPG tùy chọn); tạo draft release kèm changelog (sinh từ Conventional Commits); SBOM (`cargo cyclonedx`). Không có auto-updater (offline-first) — người dùng tự tải bản mới.
- **Ước lượng:** 1 d

### P14-T09 · Ma trận kiểm thử cài đặt & nghiệm thu
- **Thực hiện:** checklist cho từng nền tảng (Windows 10, Windows 11, Ubuntu 22.04/24.04, Zorin OS 17, Linux Mint 21/22, Fedora hiện hành, Debian 12, Arch): cài đặt → khởi chạy → kết nối TCP & SSH → chạy query → lưu mật khẩu (keyring/vault) → khôi phục phiên → gỡ cài đặt; chạy smoke E2E trong VM; điền **bảng nghiệm thu mục 16** (mỗi tiêu chí → bằng chứng: link report test/benchmark/ảnh chụp) vào `docs/acceptance/1.0.md`.
- **Tiêu chí chấp nhận:** mọi ô trong ma trận có kết quả *Pass* hoặc vấn đề đã biết có ghi chú và được bạn chấp thuận.
- **Ước lượng:** 0.75 d
