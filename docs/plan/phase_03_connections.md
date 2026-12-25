# Phase 3 — Quản lý kết nối (≈ 11 d)

**Mục tiêu phase:** đáp ứng mục 3.1–3.3 và một phần mục 12 (tiến trình kết nối).
**Điều kiện hoàn thành:** kết nối thành công tới MySQL 8.0/8.4 bằng TCP, TCP+TLS, TCP over SSH (password, key, key có passphrase); mọi lỗi kết nối phổ biến đều có giải thích EN/VI kèm gợi ý xử lý.

---

### P3-T01 · Mô hình dữ liệu Connection
- **Thực hiện:**
  1. `ConnectionConfig { id, name, folder_id, method: Tcp | TcpOverSsh, mysql: {host, port=3306, username, default_schema?}, ssh?: {host, port=22, username, auth: Password | KeyFile{path} | KeyFileWithPassphrase{path}}, tls: {mode, ca?, cert?, key?}, row_limit: u32 = 1000, color_tag?, password_mode: Store | AskEveryTime }`.
  2. Validate: tên không rỗng và duy nhất trong folder; port 1–65535; host hợp lệ (hostname/IPv4/IPv6); file key tồn tại và đọc được; row limit 1–1.000.000.
  3. Repository trong `qf-store`; secret lưu riêng (P1-T03).
- **Tiêu chí chấp nhận:** unit test validate có đủ trường hợp biên.
- **Ước lượng:** 0.5 d

### P3-T02 · Folder Group Connection
- **Thực hiện:** cây folder lồng nhau (giới hạn 5 cấp); tạo / đổi tên / xóa folder (khi xóa hỏi: chuyển connection về root hay xóa luôn); kéo-thả connection/folder để di chuyển và sắp xếp; thu gọn/mở rộng được lưu lại.
- **Tiêu chí chấp nhận:** kéo-thả chính xác bằng chuột và có thao tác thay thế bằng bàn phím (menu "Move to…").
- **Ước lượng:** 1 d

### P3-T03 · UI danh sách kết nối
- **Thực hiện:** Home dạng tile (tên, `user@host:port`, icon SSH/TLS, màu tag) và panel Connections trên Activity bar dạng tree; ô tìm kiếm lọc theo tên/host; nút **"+ New Connection"** mở popup (P3-T09); double-click → kết nối; context menu: Connect, Edit, Duplicate, Delete, Move to Folder, Copy as URI (không kèm password).
- **Ước lượng:** 1 d

### P3-T04 · Kết nối Standard TCP/IP (`qf-db`)
- **Thực hiện:** dựng `mysql_async::Opts` từ config + secret; `connect_timeout` 10 s; thiết lập session ban đầu: `SET NAMES utf8mb4`, `time_zone` giữ theo server (ADR), lấy `VERSION()`, `@@version_comment`, `CONNECTION_ID()`, `@@sql_mode`, `@@lower_case_table_names`, `@@autocommit`; nhận diện MariaDB qua `version_comment` → bật cờ best-effort; TCP keepalive.
- **Tiêu chí chấp nhận:** integration test với `mysql80`, `mysql84`, `mariadb11`.
- **Ước lượng:** 1 d

### P3-T05 · SSH tunnel (`russh`)
- **Thực hiện:**
  1. Kết nối SSH (timeout 15 s), xác thực password / public key (ed25519, ecdsa, rsa-sha2-256/512; key định dạng OpenSSH & PEM; passphrase).
  2. **Xác minh host key:** tra bảng `known_hosts` trong app (P1-T02) + đọc `~/.ssh/known_hosts` nếu có; lần đầu → dialog hiển thị fingerprint SHA256 để người dùng xác nhận (TOFU); key thay đổi → **chặn kết nối** và cảnh báo nguy cơ MITM.
  3. Local forward: bind `127.0.0.1:0` (port ngẫu nhiên, chỉ loopback) → mỗi kết nối TCP accept được mở một kênh `direct-tcpip` tới `mysql_host:mysql_port` tính từ phía SSH server.
  4. Một tunnel dùng chung cho mọi connection trong session (P3-T11); keepalive 30 s; khi tunnel rớt → đánh dấu session mất kết nối và cho phép reconnect.
  5. Đóng tunnel khi đóng session/thoát app.
- **Tiêu chí chấp nhận:** integration test với container `sshd` cho các loại khóa; test host key bị đổi → bị chặn.
- **Ước lượng:** 2 d

### P3-T06 · TLS cho MySQL
- **Thực hiện:** mode `Disabled / Preferred (mặc định) / Required / VerifyCA / VerifyIdentity`; file CA, client cert/key (PEM); dùng `rustls`; hiển thị cipher/phiên bản TLS đang dùng trong thông tin session.
- **Tiêu chí chấp nhận:** test với server bật `require_secure_transport=ON`; VerifyIdentity với CA sai → báo lỗi rõ ràng.
- **Ước lượng:** 0.5 d

### P3-T07 · Test Connection & chẩn đoán lỗi chi tiết
- **Mục tiêu:** mục 3.3 — "giải thích rõ nguyên nhân khi không thể kết nối".
- **Thực hiện:**
  1. Chạy từng bước và ghi kết quả + thời gian: (1) phân giải DNS SSH host → (2) TCP tới SSH → (3) SSH handshake/host key → (4) SSH auth → (5) mở kênh tới MySQL → (6) DNS/TCP MySQL → (7) MySQL handshake/TLS → (8) xác thực → (9) chọn default schema → (10) kiểm tra quyền cơ bản (`SHOW GRANTS`).
  2. Phân loại lỗi → `ErrorCode` + giải thích từ catalog (P3-T12). Ví dụ:
     - Connection refused → "Server không lắng nghe ở host:port hoặc bị firewall chặn" + gợi ý kiểm tra `bind-address`, port.
     - Timeout → nghi firewall/sai IP/mạng.
     - 1045 → sai user/password **hoặc** user chưa được khai báo cho host client này (`'user'@'host'`).
     - 1130 → host không được phép kết nối.
     - 1049 → default schema không tồn tại.
     - 2059/1251 → plugin xác thực không hỗ trợ.
     - 3159 → server bắt buộc TLS.
     - 1040 → quá số connection.
     - SSH: sai mật khẩu, key không được chấp nhận, key cần passphrase, `AllowTcpForwarding no` (kênh bị từ chối), host MySQL không truy cập được từ SSH server.
  3. Trả về `TestReport { steps: [{step, status, duration_ms, error?}], server_info? }`; thành công thì hiển thị version, TLS, auth plugin.
  4. Test Connection dùng connection tạm, đóng ngay sau khi xong; có thể hủy.
- **Tiêu chí chấp nhận:** integration test sinh ra ≥ 12 tình huống lỗi trên (dùng fixtures) và kiểm tra `ErrorCode` đúng.
- **Ước lượng:** 1.5 d

### P3-T08 · Tiến trình kết nối (%)
- **Thực hiện:** dùng TaskManager (P1-T06); trọng số mỗi bước (ví dụ TCP: DNS 10 %, TCP 20 %, handshake/TLS 30 %, auth 30 %, init 10 %; SSH thêm 4 bước); hiển thị progress bar + tên bước hiện tại trên tile/status bar; nút Hủy.
- **Tiêu chí chấp nhận:** % tăng đơn điệu; hủy giữa chừng giải phóng socket (kiểm tra không rò rỉ tunnel).
- **Ước lượng:** 0.5 d

### P3-T09 · Popup cấu hình kết nối
- **Thực hiện:** dialog gọn (≈ 560×520) với tab **Parameters** (Connection Name, Method [Standard TCP/IP | Standard TCP/IP over SSH], các trường MySQL; các trường SSH chỉ hiện khi chọn SSH — SSH Hostname, Port, Username, Password, Key File [nút Browse + dialog chọn file], Passphrase), **SSL**, **Advanced** (Default Schema, Row limit mặc định, color tag, chế độ lưu password); nút **Test Connection** (hiện báo cáo từng bước ngay trong dialog), **Save**, **Cancel**; validate inline; Enter = Save, Esc = Cancel; cảnh báo khi đóng mà chưa lưu thay đổi.
- **Tiêu chí chấp nhận:** E2E: tạo → test → lưu → connection xuất hiện trong danh sách → kết nối thành công.
- **Ước lượng:** 1 d

### P3-T10 · Chỉnh sửa / xóa / nhân bản kết nối
- **Thực hiện:** Edit mở cùng dialog đã điền sẵn (password để trống = giữ nguyên, có nút "Clear saved password"); Delete có xác nhận, xóa luôn secret trong keyring/vault và các tab liên quan (hỏi lưu nội dung tab); Duplicate tạo "<name> (copy)" và không copy secret trừ khi người dùng đồng ý; đang có session mở → hỏi reconnect để áp dụng cấu hình mới.
- **Tiêu chí chấp nhận:** xóa connection → không còn secret mồ côi (test).
- **Ước lượng:** 0.5 d

### P3-T11 · Session Manager (connection runtime)
- **Mục tiêu:** hiện thực mô hình mục 4.2 của Master Plan.
- **Thực hiện:**
  1. `Session { id, config, tunnel?, control_conn, tab_conns: HashMap<TabId, Conn>, job_conns, default_schema, server_info, state }`.
  2. Connection của tab tạo lười (khi chạy query lần đầu); áp `USE default_schema`.
  3. Ping/keepalive mỗi 60 s khi rảnh; phát hiện mất kết nối (2006/2013) → tự reconnect **một lần** cho câu tiếp theo nếu không có transaction đang mở; nếu đang có transaction → báo lỗi, không reconnect âm thầm (tránh mất trạng thái transaction mà người dùng không biết).
  4. Theo dõi trạng thái transaction của mỗi tab (`@@in_transaction` / server status flags) → hiển thị biểu tượng "transaction đang mở" trên tab, cảnh báo khi đóng tab/session.
  5. Đóng session: rollback transaction đang mở (sau khi người dùng xác nhận), đóng conn, đóng tunnel.
  6. Nhiều session song song (nhiều connection mở cùng lúc).
- **Tiêu chí chấp nhận:** integration test: 2 tab chạy query song song; kill server conn → reconnect đúng quy tắc.
- **Ước lượng:** 1.5 d

### P3-T12 · Catalog giải thích lỗi EN/VI
- **Thực hiện:** `ui/src/lib/i18n/errors.{en,vi}.ts`: với mỗi `ErrorCode` có *title*, *nguyên nhân có thể*, *cách khắc phục*; với lỗi MySQL server hiển thị thêm mã + SQLSTATE + message gốc; nội dung đối chiếu với MySQL Error Reference (không tự suy diễn).
- **Tiêu chí chấp nhận:** mọi `ErrorCode` có bản dịch ở cả hai ngôn ngữ (test parity).
- **Ước lượng:** 0.5 d
