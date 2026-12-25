# Phase 9 — Users & Privileges (≈ 8 d)

**Mục tiêu phase:** đáp ứng mục 3.4, tổ chức theo màn hình *Users and Privileges* của MySQL Workbench.
**Nguyên tắc:** chỉ dùng câu lệnh chuẩn `CREATE USER` / `ALTER USER` / `RENAME USER` / `DROP USER` / `GRANT` / `REVOKE` / `SET DEFAULT ROLE` — **không sửa trực tiếp bảng `mysql.*`**; mọi thay đổi đều qua Review SQL (P4-T11).
**Điều kiện hoàn thành:** integration test cho MySQL 8.0 & 8.4 cho toàn bộ luồng tạo/sửa/xóa user, cấp/thu hồi quyền, role; user thiếu quyền quản trị thấy giao diện read-only với giải thích rõ ràng.

---

### P9-T01 · Phát hiện quyền của user hiện tại & đọc danh sách account
- **Thực hiện:** `SHOW GRANTS FOR CURRENT_USER()` → xác định có `CREATE USER`, `GRANT OPTION`, `SELECT` trên `mysql.*`, các dynamic privilege (`ROLE_ADMIN`, `SYSTEM_USER`…); đọc account từ `mysql.user` (user, host, plugin, `account_locked`, `password_expired`, `password_last_changed`, `password_lifetime`, `max_questions`, `max_updates`, `max_connections`, `max_user_connections`) nếu có quyền; fallback: thông báo "cần quyền SELECT trên mysql.* hoặc CREATE USER"; quyền chi tiết của từng account lấy bằng `SHOW GRANTS FOR 'u'@'h'` rồi parse (parser trong `qf-sql::grants`) thành model có cấu trúc (global / schema / table / column / routine / proxy / role).
- **Tiêu chí chấp nhận:** parser GRANT ≥ 40 test case (định danh có quote, wildcard `%`/`_` trong tên schema, `WITH GRANT OPTION`, quyền cột `SELECT (a,b)`, role grants).
- **Ước lượng:** 1.5 d

### P9-T02 · Màn hình danh sách user
- **Thực hiện:** bảng bên trái: User · From Host · Auth plugin · trạng thái (locked/expired); tìm kiếm; nút Add Account / Delete / Refresh / Expire Password / Lock-Unlock; nút Revoke All Privileges; panel chi tiết bên phải có các tab P9-T03..T07; cảnh báo khi đang sửa chính user đang đăng nhập (có thể tự khóa mình).
- **Ước lượng:** 1 d

### P9-T03 · Tab Login
- **Thực hiện:** Login Name, Host (gợi ý `%`, `localhost`, `127.0.0.1`, mạng con dạng `192.168.1.%`), Authentication Type (`caching_sha2_password` mặc định; `mysql_native_password` chỉ hiển thị nếu server hỗ trợ — trên 8.4 plugin này bị tắt mặc định → hiển thị trạng thái chính xác), Password + Confirm (đo độ mạnh mật khẩu; nếu server có component `validate_password` thì đọc chính sách tương ứng), Account locked, Password expire (NOW / INTERVAL N DAY / NEVER / DEFAULT), Require SSL/X509 (tùy chọn); đổi tên user/host → `RENAME USER`.
- **Ước lượng:** 1 d

### P9-T04 · Tab Account Limits
- **Thực hiện:** Max queries / updates / connections per hour, Max user connections (0 = không giới hạn) → `ALTER USER … WITH MAX_QUERIES_PER_HOUR …`; validate số nguyên ≥ 0.
- **Ước lượng:** 0.25 d

### P9-T05 · Tab Administrative Roles
- **Thực hiện:** danh sách vai trò quản trị tương tự Workbench: DBA, MaintenanceAdmin, ProcessAdmin, UserAdmin, SecurityAdmin, MonitorAdmin, DBManager, DBDesigner, ReplicationAdmin, BackupAdmin, Custom; mỗi vai trò ánh xạ tới tập **global privileges** (bảng ánh xạ đối chiếu tài liệu Workbench & danh sách quyền của MySQL 8 — ghi nguồn trong code); danh sách global privilege dạng checkbox (static: SELECT, INSERT, …, SUPER (deprecated — hiển thị cảnh báo), PROCESS, RELOAD, SHUTDOWN, FILE, REPLICATION …) và **dynamic privileges** đọc từ server (`SHOW PRIVILEGES` / `INFORMATION_SCHEMA.USER_PRIVILEGES`); tick role → tick các quyền tương ứng; sửa quyền làm vai trò không còn khớp → hiển thị "Custom".
- **Tiêu chí chấp nhận:** danh sách quyền lấy từ server (không hard-code cứng cho mọi phiên bản), test trên 8.0 và 8.4.
- **Ước lượng:** 1.5 d

### P9-T06 · Tab Schema Privileges
- **Thực hiện:** danh sách mục quyền theo schema (`schema`, pattern có wildcard, hoặc "All schemas" `*`): Add Entry (chọn schema có sẵn / nhập pattern / tất cả) → bảng checkbox: Object rights (SELECT, INSERT, UPDATE, DELETE, EXECUTE, SHOW VIEW), DDL rights (CREATE, ALTER, REFERENCES, INDEX, CREATE VIEW, CREATE ROUTINE, ALTER ROUTINE, EVENT, DROP, TRIGGER), Other (GRANT OPTION, CREATE TEMPORARY TABLES, LOCK TABLES); nút Select "ALL" / Unselect; quyền cấp bảng/cột (hiển thị và cho phép sửa cơ bản: chọn bảng → quyền, chọn cột cho SELECT/INSERT/UPDATE/REFERENCES); "quyền thực thi truy vấn" (mục 3.4) thể hiện qua nhóm Object rights + EXECUTE trên routine.
- **Ước lượng:** 1.5 d

### P9-T07 · Role của MySQL 8
- **Thực hiện:** tạo/xóa role (`CREATE ROLE`/`DROP ROLE`); cấp quyền cho role (dùng lại tab P9-T05/T06); gán role cho user (`GRANT role TO user`), đặt default roles (`SET DEFAULT ROLE … TO …`); hiển thị role hiện có trong danh sách (phân biệt bằng icon); MariaDB: best-effort (cú pháp role khác — ẩn khi không hỗ trợ).
- **Ước lượng:** 0.75 d

### P9-T08 · Sinh SQL, Review & Apply, kiểm thử
- **Thực hiện:** diff model cũ ↔ mới → danh sách câu tối thiểu (GRANT cho quyền thêm, REVOKE cho quyền bỏ, ALTER USER cho thuộc tính); password **không hiển thị** trong Review SQL (hiển thị `IDENTIFIED BY '***'`) và không ghi vào Output/log; Apply tuần tự, lỗi ở câu nào báo câu đó (GRANT không có transaction — thông báo trạng thái đã áp dụng một phần nếu xảy ra lỗi); refresh lại từ server sau khi Apply.
- **Tiêu chí chấp nhận:** integration test: tạo user → cấp quyền schema → đăng nhập bằng user đó và kiểm tra quyền thực tế (được SELECT, không được DROP) → thu hồi → xóa user.
- **Ước lượng:** 0.5 d
