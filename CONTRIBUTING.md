# Đóng góp vào QueryForge

Cảm ơn bạn đã tham gia phát triển **QueryForge**. Mọi thay đổi đều tuân theo quy trình kỹ thuật 2 phân khúc (`B1–B8`) và chuẩn hoàn thành (Definition of Done) của dự án.

## 1. Quy trình làm việc (B1–B8)

Xem chi tiết tại [docs/process/definition_of_done.md](docs/process/definition_of_done.md):
- **Phân khúc 1:** `B1` (Phân tích yêu cầu & edge cases) → `B2` (Đề xuất ≥ 2 phương án khi không hiển nhiên) → `B3` (Đánh giá & viết ADR tại `docs/adr/` nếu là quyết định kiến trúc lớn).
- **Phân khúc 2:** `B4` (Viết code) → `B5` (Review code & kiểm tra tác động chéo) → `B6` (Viết & chạy test) → `B7` (Sửa lỗi) → `B8` (Chạy lại toàn bộ test + regression + cập nhật `docs/plan/PROGRESS.md`).

## 2. Quy ước đặt tên nhánh & Commit

- **Nhánh (Branch):**
  - `feat/<task-id>-<short-slug>` (ví dụ: `feat/p1-t01-app-error`)
  - `fix/<short-slug>`
  - `docs/<short-slug>`
  - `chore/<short-slug>`
- **Commit (Conventional Commits):**
  - `<type>(<scope>): <description>`
  - Các `type` chính: `feat`, `fix`, `refactor`, `test`, `docs`, `perf`, `chore`, `ci`.
  - Ví dụ: `feat(qf-core): add unified AppError and MySQL error mapping`

## 3. Chạy kiểm tra cục bộ

### Rust Workspace
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### UI (`ui/`)
```bash
pnpm --dir ui lint
pnpm --dir ui check
pnpm --dir ui test
```

### Integration Fixtures (Docker)
- **Windows (PowerShell):** `.\scripts\fixtures-up.ps1`
- **Linux / macOS:** `./scripts/fixtures-up.sh`

## 4. Nguyên tắc bảo mật bắt buộc
- Không đưa secrets/passwords vào log, `AppError.detail`, SQLite hay file cấu hình.
- Không dùng `{@html}` với dữ liệu từ database trong Svelte.
- Không thêm bất kỳ kết nối mạng ngoài nào (QueryForge là ứng dụng offline-first).
