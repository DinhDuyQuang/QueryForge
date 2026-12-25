# ADR-0007: Offline EXPLAIN Rule Engine & Database Diagram Read-only

| Thuộc tính | Giá trị |
|---|---|
| **Trạng thái** | `Accepted` |
| **Ngày** | `2026-12-25` |
| **Task liên quan** | `P0-T04`, `P10-*`, `P11-*` |

## 1. Bối cảnh & Phân tích yêu cầu (B1)
- **Mục tiêu:** Cung cấp phân tích hiệu năng truy vấn (`EXPLAIN`, `EXPLAIN FORMAT=JSON`, `EXPLAIN ANALYZE`) kèm gợi ý index hoàn toàn offline (không AI/LLM), và Database Diagram trực quan hóa schema hiện có.
- **Phạm vi:** `qf-db` (explain & rule engine), `ui/` (Visual Explain, `@xyflow/svelte` + `elkjs` diagram).
- **Điều kiện & ràng buộc:**
  - 100% offline, không gửi SQL hay metadata schema ra ngoài.
  - Database Diagram ở v1 là **reverse-engineered, read-only** (kéo/thả, auto-layout, zoom, export PNG/SVG, 1 hoặc nhiều schema).

## 2. Các phương án xem xét (B2)

### Phương án A: Deterministic Offline Rule Engine + `@xyflow/svelte` + `elkjs` (Web Worker)
- Mô tả ngắn gọn: Parse JSON/tree từ `EXPLAIN FORMAT=JSON` và `EXPLAIN ANALYZE` ở Rust, áp dụng bộ rule xác định (Full Table Scan, Filesort, Temporary Table, Implicit Type Conversion, Function on Indexed Column, Non-selective Index...) để sinh cảnh báo và đề xuất `CREATE INDEX`. Diagram dùng `@xyflow/svelte` và chạy `elkjs` trong Web Worker để tránh block UI thread.
- Ưu điểm: Nhanh, giải thích được (deterministic), offline tuyệt đối, `elkjs` layout đồ thị FK nhiều bảng đẹp và không đơ UI.
- Nhược điểm: Rule engine chỉ bao phủ các anti-pattern phổ biến (có thể mở rộng dần qua rule mới).

### Phương án B: Dùng local LLM hoặc viết layout đồ thị thủ công
- Mô tả ngắn gọn: Nhúng model LLM cục bộ hoặc tự viết Sugiyama layout.
- Ưu điểm: LLM linh hoạt câu chữ.
- Nhược điểm: Model LLM quá nặng cho app desktop nhẹ; tự viết graph layout tốn nhiều công và dễ chồng chéo cạnh.

## 3. Đánh giá phương án (B3)

| Tiêu chí | Phương án A | Phương án B | Ghi chú |
|---|---|---|---|
| **Tính đúng đắn** | Cao (rule dựa trên EXPLAIN thật) | Thấp hơn (LLM dễ hallucinate index) | |
| **Tính khả thi** | Rất cao | Thấp | |
| **Hiệu năng (CPU/RAM/I/O)** | Rất tốt (`elkjs` chạy Worker) | Kém | |
| **Bảo mật & quyền riêng tư** | Tuyệt đối offline | Tương tự | |
| **Khả năng bảo trì** | Dễ mở rộng từng rule có unit test | Khó kiểm soát | |
| **Tác động tới module khác** | Lưu layout vào `diagram_layouts` trong `qf-store` | Tương tự | |

## 4. Quyết định
Chọn **Phương án A (Offline EXPLAIN Rule Engine + `@xyflow/svelte` + `elkjs` trong Web Worker)**.

## 5. Hệ quả & Rủi ro
- **Thay đổi cần thực hiện:** Triển khai parser + rule engine ở `P10` và diagram canvas ở `P11`.
- **Rủi ro & cách giảm thiểu:** Schema quá lớn (hàng trăm bảng) gây lag khi layout → chạy `elkjs` trong Web Worker, hỗ trợ lọc bảng/schema và lazy render.
- **Kế hoạch kiểm chứng / benchmark:** Unit test từng rule EXPLAIN trên fixture JSON thật của MySQL 8.0/8.4; test diagram 100 bảng.
