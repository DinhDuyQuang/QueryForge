# Báo cáo Baseline Hiệu năng & Máy tham chiếu (`P0-T07`)

| Thuộc tính | Giá trị |
|---|---|
| **Ngày đo** | `2026-12-25` |
| **Task** | `P0-T07` |
| **Mục đích** | Thiết lập số đo gốc để chốt các chỉ tiêu K1–K13 trong [Master Plan](../plan/00_master_plan.md) |

---

## 1. Cấu hình máy tham chiếu

| Thành phần | Thông số đo thực tế |
|---|---|
| **OS** | Microsoft Windows 11 Pro (10.0.26300) |
| **CPU** | Intel(R) Core(TM) i7-10750H CPU @ 2.60GHz (6 cores / 12 threads) |
| **RAM** | 23.8 GB |
| **Container Engine** | Docker Desktop 28.0.0 (`mysql:8.0`, `mysql:8.4`, `mariadb:11`) |
| **Toolchain** | `rustc 1.101.0`, `pnpm 12.30.1`, Vite `6.4.6` |

---

## 2. Số đo Baseline ban đầu (App trống + Fixtures)

| Hạng mục | Số đo quan sát được | Ghi chú |
|---|---|---|
| **Release Binary (`queryforge.exe`)** | `4,669,440 bytes` (**4.45 MB**) | Build `tauri build --no-bundle` (`lto = "thin"`, `strip = true`, `panic = "abort"`) |
| **UI Production Bundle (`ui/dist`)** | `index.html` 0.39 kB · CSS 0.43 kB · JS 24.96 kB (gzip 9.71 kB) | Svelte 5 shell tối giản (P0-T02) |
| **Streaming 1M dòng (`mysql_async`)** | `642.54 ms` – `1072.52 ms` (~`932k` – `1.55M` rows/sec) | Đo trên `qf-mysql84` tại `P0-T05` |
| **Baseline `mysql` CLI import (200k dòng / 38.75 MB)** | `3.90 s` (~`9.9 MB/s`) | `gen-large.rs 200000 \| docker exec -i qf-mysql84 mysql ...` |
| **Baseline `mysqldump` (200k dòng / 38.75 MB)** | `0.38 s` (~`102 MB/s` local) | `docker exec qf-mysql84 mysqldump --single-transaction ...` |
| **Cold start / RAM idle (Win & Linux)** | *Đo chi tiết ở P2/P13* | App hiện là shell trống; sẽ đo đầy đủ sau khi có UI Shell (M1) và trên Ubuntu 22.04 |

---

## 3. Bảng chỉ tiêu K1–K13 đã chốt

| Mã | Chỉ tiêu | Ngưỡng mục tiêu | Trạng thái baseline |
|---|---|---|---|
| **K1** | Cold start (mở đến tương tác) | ≤ 1.5 s (Win11 & Ubuntu) | Giữ nguyên ngưỡng |
| **K2** | RAM khi idle (1 connection mở) | ≤ 150 MB | Giữ nguyên ngưỡng |
| **K3** | RAM khi hiển thị 100k dòng ở grid | ≤ 300 MB | Giữ nguyên ngưỡng |
| **K4** | Cuộn Result Grid (100k dòng × 50 cột) | ≥ 55 FPS | Giữ nguyên ngưỡng |
| **K5** | Kết nối TCP trực tiếp | ≤ 500 ms | Giữ nguyên ngưỡng |
| **K6** | Kết nối qua SSH tunnel | ≤ 2.0 s | Giữ nguyên ngưỡng |
| **K7** | Hủy truy vấn đang chạy (`KILL QUERY`) | ≤ 500 ms | Khả thi (`P0-T05` đã xác minh hủy & tái sử dụng conn) |
| **K8** | Đọc metadata 200 bảng (navigator) | ≤ 1.0 s | Giữ nguyên ngưỡng |
| **K9** | SQL Suggestion popup latency | ≤ 50 ms | Giữ nguyên ngưỡng |
| **K10** | Export SQL 1 GB (streaming) | ≤ 1.2× `mysqldump` (~10–15 s local / tốc độ đĩa) | Đã có mốc `mysqldump` 38.75 MB = 0.38 s |
| **K11** | Import SQL 1 GB (streaming) | ≤ 1.3× `mysql` CLI (~100–130 s cho 1 GB tương đương) | Đã có mốc `mysql` CLI 38.75 MB = 3.90 s |
| **K12** | Kết nối mạng ngoài không mong muốn | `0` packet | Kiểm chứng tại `P13-T05` |
| **K13** | Secret plaintext trong DB/log/config | `0` lần xuất hiện | Kiểm chứng tự động từ `P1-T03`/`P1-T04` và `P13-T05` |
