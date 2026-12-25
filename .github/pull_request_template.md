## Mô tả thay đổi
- **Task ID (trong `docs/plan/PROGRESS.md`):** `PX-TYY`
- **Tóm tắt ngắn gọn:**

---

## Phân khúc 1 — Phân tích & Thiết kế (B1 → B3)

### B1. Phân tích yêu cầu
- Mục tiêu & phạm vi:
- Ràng buộc (hiệu năng / bảo mật / đa nền tảng / offline):
- Edge cases đã xác định:

### B2–B3. Phương án & Đánh giá
- Phương án đã chọn (và các phương án đã cân nhắc nếu không hiển nhiên):
- ADR liên quan (nếu có): `docs/adr/NNNN-...md`
- Tác động tới các module/crate khác:

---

## Phân khúc 2 — Triển khai & Kiểm chứng (B4 → B8)

### Kiểm thử đã chạy
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `pnpm lint && pnpm check && pnpm test` (nếu có thay đổi UI)
- [ ] Integration tests (`docker compose` fixtures) — nếu liên quan DB/SSH/Transfer
- [ ] Regression check & cập nhật `docs/plan/PROGRESS.md`

### Ghi chú bổ sung / Ảnh chụp màn hình (nếu có thay đổi UI)
