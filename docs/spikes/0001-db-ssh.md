# Spike Report 0001: `mysql_async` + `russh` + `KILL QUERY` + `keyring`

| Thuộc tính | Giá trị |
|---|---|
| **Task** | `P0-T05` |
| **Ngày thực hiện** | `2026-12-25` |
| **Môi trường** | Windows 11 Pro (10.0.26300), Intel Core i7-10750H, 23.8 GB RAM, Docker Desktop 28.0.0 |
| **Thư viện kiểm chứng** | `mysql_async 0.35.1` (`default-rustls`), `russh 0.52.1`, `keyring 3.6.3` |
| **Code spike** | [`spikes/db-ssh-spike/src/main.rs`](../../spikes/db-ssh-spike/src/main.rs) |

---

## 1. Kết quả kiểm chứng chi tiết

| # | Hạng mục kiểm chứng | Kết quả | Số đo / Chi tiết quan sát được |
|---|---|---|---|
| 1 | **Auth & TLS** | ✅ Đạt | - `MySQL 8.0.46` (TLS & non-TLS `caching_sha2_password`)<br>- `MySQL 8.4.13` (TLS & non-TLS `caching_sha2_password`)<br>- `MariaDB 11.8.10` (non-TLS) |
| 2 | **Streaming 1,000,000 dòng (`query_iter`)** | ✅ Đạt | `1,000,000` dòng trong `642.54 ms` – `1072.52 ms` (~`932k` – `1.55M` rows/sec) |
| 3 | **Multi-result-set (`CALL`)** | ✅ Đạt | `CALL qf_test.sp_customer_orders(1, @cnt, @min)` trả về đủ 2 result set (`1` dòng, `2` dòng) và đọc được `OUT @cnt = Some(2)` |
| 4 | **Hủy truy vấn an toàn (`KILL QUERY`)** | ✅ Đạt | `conn_a` nhận đúng MySQL error `1317 (Query execution was interrupted)` khi `conn_b` chạy `KILL QUERY <id>`, sau đó `conn_a` chạy tiếp `SELECT 1` bình thường |
| 5 | **SSH Tunnel (`russh 0.52.1`)** | ✅ Đạt | - Callback `check_server_key` đọc được `SHA256` fingerprint<br>- Xác thực Password (`qf_ssh`) thành công<br>- Xác thực Ed25519 key (`id_ed25519`) thành công<br>- Forward TCP (`channel_open_direct_tcpip` → `mysql84:3306`) và chạy `SELECT VERSION()` = `8.4.13` thành công |
| 6 | **OS Keyring (`keyring 3.6.3`)** | ✅ Đạt | Windows Credential Manager `set_password` / `get_password` / `delete_credential` round-trip thành công |

---

## 2. Phát hiện kỹ thuật & Lưu ý triển khai

1. **TLS thuần Rust (`default-rustls`) trên Windows:**
   - Dùng `mysql_async` với `features = ["default-rustls"]` giúp biên dịch trên Windows mà không cần cài đặt OpenSSL C library ngoài, đồng thời hỗ trợ đầy đủ `caching_sha2_password` cả khi bật và tắt TLS.
2. **Hành vi đặc biệt của `SELECT SLEEP()` với `KILL QUERY`:**
   - Trong MySQL, hàm `SLEEP(n)` tự bắt tín hiệu `KILL QUERY` và trả về giá trị `1` (kết thúc không lỗi) thay vì ném lỗi `1317 (ER_QUERY_INTERRUPTED)`. Các truy vấn SELECT/DML thực tế đều ném lỗi `1317`.
   - **Hệ quả cho `P5-T11`:** Integration test kiểm chứng `1317` phải dùng truy vấn tính toán/scan thực tế thay vì `SELECT SLEEP()`.
3. **Host Key Verification trong `russh`:**
   - `client::Handler::check_server_key` trả về `PublicKey` có sẵn `.fingerprint(HashAlg::Sha256)`, rất thuận tiện để đối chiếu và lưu vào bảng `known_hosts` của `qf-store`.
4. **Linux Secret Service:**
   - Đã kiểm chứng trên Windows; trường hợp Linux không có Secret Service daemon (headless/container) sẽ được kiểm chứng tiếp trong CI Ubuntu (`dbus-run-session` + `gnome-keyring`) tại `P1-T03`.

---

## 3. Quyết định (Go / No-Go)

**GO — Giữ nguyên bộ thư viện đã chọn (`mysql_async` + `russh` + `keyring`)** cho toàn bộ `qf-db` và `qf-store`. Không cần đổi sang `ssh2` hay `sqlx`.
