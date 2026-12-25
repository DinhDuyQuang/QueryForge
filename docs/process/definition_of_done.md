# QueryForge — Definition of Done (DoD)

> Áp dụng bắt buộc cho mọi task (`P0-T01` → `P14-T09`) và mọi thay đổi code theo **Mục 14 & Mục 15** của `QueryForge_Requirements.md`.
> Không task nào được đánh dấu `✅ Done` trong `docs/plan/PROGRESS.md` khi chưa hoàn tất đầy đủ checklist này.

---

## 1. Phân khúc 1 — Phân tích & lựa chọn phương pháp (Trước khi viết code)

- [ ] **B1 — Phân tích chi tiết yêu cầu:** Đã xác định rõ mục tiêu, phạm vi, điều kiện, ràng buộc, cấu trúc dữ liệu, hợp đồng IPC (nếu có) và các trường hợp biên.
- [ ] **B2 — Chọn lọc phương pháp thực hiện:** Đã xem xét tối thiểu 2 phương án (nếu có lựa chọn thiết kế/thư viện/thuật toán không hiển nhiên).
- [ ] **B3 — Đánh giá phương pháp:** Đã đánh giá tính đúng đắn, tính khả thi, hiệu năng, bảo mật (không lộ secret, không mở kết nối ngoài ý muốn), khả năng bảo trì và **tác động tới các module khác**. Quyết định lớn đã được ghi thành ADR trong `docs/adr/NNNN-*.md`.

## 2. Phân khúc 2 — Sinh code, đánh giá & kiểm thử

- [ ] **B4 — Gen code:** Triển khai đúng phương án đã chọn ở B3; không tạo abstraction thừa, không để code/comment chưa hoàn thiện gây hiểu nhầm.
- [ ] **B5 — Phân tích & đánh giá code:** Tự review kỹ logic, xử lý lỗi (`AppError`), không `unwrap()` ngoài test, không log/lưu plaintext secret, kiểm tra ảnh hưởng chéo giữa các module.
- [ ] **B6 — Kiểm thử:** Đã viết và chạy đủ unit test, integration test (với MySQL/SSH fixtures khi liên quan DB) và E2E test (khi có UI) đúng theo mục *Kiểm thử* của task.
- [ ] **B7 — Sửa code:** Đã khắc phục toàn bộ lỗi, warning hoặc hành vi sai phát hiện trong B5–B6.
- [ ] **B8 — Kiểm thử lại:** Đã chạy lại kiểm thử sau lần sửa cuối cùng và tất cả đều pass.

## 3. Quality Gate (CI & Local)

- [ ] `cargo fmt --check` pass.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` pass.
- [ ] `cargo test --workspace` pass (và `cargo test -p qf-db -p qf-transfer --features it` nếu động chạm DB/SSH/Transfer).
- [ ] `pnpm lint`, `pnpm check`, `pnpm test` pass (nếu có thay đổi trong `ui/`).
- [ ] TypeScript bindings (`ts-rs`) đồng bộ với Rust DTO (nếu thay đổi IPC).

## 4. Nguyên tắc kiểm soát thay đổi & Cập nhật tiến độ

- [ ] **Regression Testing:** Đã xác định các module có khả năng bị ảnh hưởng và chạy kiểm thử hồi quy tương ứng.
- [ ] **Chứng cứ kiểm chứng:** Chỉ báo cáo những gì đã thực sự chạy và quan sát được sau lần sửa cuối; số liệu hiệu năng/bảo mật có log/báo cáo đối chứng.
- [ ] **Cập nhật Progress Tracker:** Đã cập nhật trạng thái task (`✅ Done`), bước `B8`, bảng tổng hợp phase, mục *Trạng thái hiện tại*, *Handoff Notes*, và *Session Log* trong `docs/plan/PROGRESS.md`.
