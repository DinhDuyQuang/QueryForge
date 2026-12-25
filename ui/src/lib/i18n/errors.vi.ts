import type { ErrorCode } from '../ipc/bindings/ErrorCode';
import type { ErrorExplanation } from './errors.en';

export const ERROR_CATALOG_VI: Record<ErrorCode, ErrorExplanation> = {
  'Conn.Refused': {
    title: 'Kết nối bị từ chối (Connection Refused)',
    causes: [
      'Dịch vụ MySQL hoặc SSH chưa chạy trên host và port đích.',
      'Server cấu hình bind-address=127.0.0.1 nhưng bạn đang kết nối từ xa.',
      'Firewall trên máy chủ hoặc mạng đang chặn port này.',
    ],
    fixes: [
      'Kiểm tra dịch vụ MySQL/SSH đang chạy và lắng nghe đúng port.',
      'Kiểm tra bind-address trong my.cnf hoặc dùng SSH tunnel nếu MySQL chỉ mở nội bộ.',
      'Mở port tương ứng trên firewall.',
    ],
  },
  'Conn.Timeout': {
    title: 'Quá thời gian kết nối (Timeout)',
    causes: [
      'Địa chỉ IP/hostname không phản hồi hoặc gói tin bị firewall âm thầm chặn.',
      'VPN hoặc mạng nội bộ chưa được kết nối.',
    ],
    fixes: [
      'Kiểm tra lại hostname/IP và port.',
      'Đảm bảo VPN hoặc mạng nội bộ đang hoạt động.',
      'Kiểm tra Security Group / Firewall phía server.',
    ],
  },
  'Conn.HostUnreachable': {
    title: 'Không thể định tuyến tới Host / Lỗi DNS',
    causes: [
      'Không phân giải được tên miền (DNS).',
      'Không có đường định tuyến mạng tới địa chỉ IP đích.',
    ],
    fixes: [
      'Kiểm tra chính tả hostname hoặc thử nhập trực tiếp địa chỉ IP.',
      'Kiểm tra kết nối mạng và cấu hình DNS.',
    ],
  },
  'Conn.Lost': {
    title: 'Mất kết nối tới Server',
    causes: [
      'Đường truyền mạng hoặc SSH tunnel bị ngắt giữa chừng.',
      'MySQL server đã đóng kết nối (do wait_timeout hoặc lệnh KILL).',
    ],
    fixes: [
      'Kết nối lại tới server và chạy lại câu lệnh.',
      'Nếu đang trong transaction, kiểm tra lại dữ liệu vì các thay đổi chưa commit đã bị rollback.',
    ],
  },
  'Conn.ServerGoneAway': {
    title: 'MySQL Server Has Gone Away (2006)',
    causes: [
      'Kết nối rảnh quá thời gian wait_timeout của MySQL.',
      'Gói tin SQL vượt quá max_allowed_packet.',
      'Server vừa khởi động lại.',
    ],
    fixes: [
      'Kết nối lại để mở session mới.',
      'Tăng max_allowed_packet hoặc chia nhỏ câu lệnh lớn.',
    ],
  },
  'Conn.PoolExhausted': {
    title: 'Quá số kết nối tối đa (1040)',
    causes: ['MySQL đã đạt giới hạn max_connections.'],
    fixes: ['Đóng bớt các session không dùng hoặc tăng max_connections trên server.'],
  },
  'Conn.AlreadyOpen': {
    title: 'Kết nối đã được mở',
    causes: ['Đã có session hoạt động cho hồ sơ kết nối này.'],
    fixes: ['Sử dụng session hiện tại hoặc ngắt kết nối trước khi mở lại.'],
  },
  'Conn.NotFound': {
    title: 'Không tìm thấy kết nối',
    causes: ['Hồ sơ kết nối hoặc session ID không còn tồn tại.'],
    fixes: ['Làm mới danh sách kết nối và thử lại.'],
  },
  'Ssh.AuthFailed': {
    title: 'Xác thực SSH thất bại',
    causes: [
      'Sai SSH username hoặc password.',
      'Public key chưa được thêm vào ~/.ssh/authorized_keys trên SSH server.',
    ],
    fixes: [
      'Kiểm tra lại SSH username, password hoặc tệp private key.',
      'Đảm bảo public key tương ứng đã có trong ~/.ssh/authorized_keys.',
    ],
  },
  'Ssh.HostKeyMismatch': {
    title: 'Cảnh báo bảo mật: SSH Host Key không khớp!',
    causes: [
      'Khóa máy chủ SSH đã thay đổi so với lần tin cậy trước đó.',
      'Server vừa cài lại hệ điều hành hoặc có nguy cơ tấn công giả mạo (MITM).',
    ],
    fixes: [
      'KHÔNG kết nối tiếp nếu chưa xác minh fingerprint mới với quản trị viên.',
      'Nếu server thực sự vừa đổi khóa hợp lệ, hãy xóa bản ghi cũ trong known_hosts.',
    ],
  },
  'Ssh.HostKeyUnknown': {
    title: 'SSH Host Key chưa được tin cậy',
    causes: ['Lần đầu kết nối tới máy chủ SSH này (cần xác nhận TOFU).'],
    fixes: ['Kiểm tra SHA-256 fingerprint và bấm Tin cậy (Trust) để lưu vào known_hosts.'],
  },
  'Ssh.ChannelFailed': {
    title: 'Mở kênh chuyển tiếp SSH thất bại',
    causes: [
      'SSH server cấu hình AllowTcpForwarding no.',
      'Host:port của MySQL không truy cập được từ phía SSH server.',
    ],
    fixes: [
      'Bật AllowTcpForwarding yes trong /etc/ssh/sshd_config.',
      'Kiểm tra lại MySQL host/port nhìn từ bên trong SSH server (ví dụ 127.0.0.1:3306).',
    ],
  },
  'Ssh.KeyInvalid': {
    title: 'Private Key SSH không hợp lệ',
    causes: ['Định dạng tệp khóa không được hỗ trợ hoặc tệp bị hỏng.'],
    fixes: ['Sử dụng private key chuẩn OpenSSH hoặc PEM (Ed25519, ECDSA, RSA).'],
  },
  'Ssh.PassphraseRequired': {
    title: 'Private Key SSH cần Passphrase',
    causes: ['Khóa riêng tư được mã hóa và cần passphrase (hoặc passphrase không đúng).'],
    fixes: ['Chọn phương thức "Key File + Passphrase" và nhập đúng passphrase.'],
  },
  'Ssh.TunnelClosed': {
    title: 'SSH Tunnel đã đóng',
    causes: ['Kết nối SSH transport bị ngắt đột ngột.'],
    fixes: ['Kết nối lại session để thiết lập lại đường hầm SSH.'],
  },
  'Tls.HandshakeFailed': {
    title: 'Bắt tay TLS thất bại',
    causes: [
      'Server không hỗ trợ TLS hoặc bắt buộc TLS (require_secure_transport=ON).',
      'Không tương thích giao thức/cipher TLS.',
    ],
    fixes: [
      'Đổi SSL Mode sang Required (nếu server bắt buộc TLS) hoặc Disabled (nếu server không bật TLS).',
    ],
  },
  'Tls.CertInvalid': {
    title: 'Chứng chỉ TLS không hợp lệ hoặc chưa được tin cậy',
    causes: [
      'Server dùng chứng chỉ tự ký (self-signed) nhưng chưa cung cấp tệp CA.',
      'Hostname trên chứng chỉ không khớp với host kết nối (VerifyIdentity).',
    ],
    fixes: [
      'Chọn tệp CA certificate (PEM) trong tab SSL.',
      'Dùng VerifyCA thay cho VerifyIdentity nếu hostname khác nhau, hoặc Preferred/Required cho môi trường dev.',
    ],
  },
  'Tls.CaNotFound': {
    title: 'Không tìm thấy tệp CA Certificate',
    causes: ['Đường dẫn tệp CA không tồn tại hoặc không có quyền đọc.'],
    fixes: ['Chọn lại tệp PEM hợp lệ trong tab SSL.'],
  },
  'Auth.AccessDenied': {
    title: 'Từ chối truy cập (1045 / 1130)',
    causes: [
      'Sai tên đăng nhập hoặc mật khẩu MySQL.',
      "User MySQL chưa được cấp quyền truy cập từ địa chỉ host hiện tại ('user'@'host').",
    ],
    fixes: [
      'Kiểm tra lại MySQL username và password.',
      "Kiểm tra quyền host của user trong MySQL (ví dụ 'user'@'%' hoặc 'user'@'127.0.0.1' khi qua SSH).",
    ],
  },
  'Auth.PluginUnsupported': {
    title: 'Plugin xác thực không được hỗ trợ (2059 / 1251)',
    causes: ['Server yêu cầu plugin xác thực mà client chưa hỗ trợ.'],
    fixes: ['Đổi user sang caching_sha2_password hoặc mysql_native_password.'],
  },
  'Auth.PasswordExpired': {
    title: 'Mật khẩu tài khoản đã hết hạn (1820)',
    causes: ['Mật khẩu MySQL user đã hết hạn và cần đổi mới.'],
    fixes: ['Đổi mật khẩu bằng ALTER USER ... IDENTIFIED BY ...'],
  },
  'Sql.Syntax': {
    title: 'Lỗi cú pháp SQL (1064)',
    causes: ['Sai ngữ pháp SQL, thiếu dấu nháy hoặc dùng từ khóa chưa bọc backtick.'],
    fixes: ['Kiểm tra lại cú pháp gần vị trí báo lỗi hoặc bọc tên định danh bằng dấu `.'],
  },
  'Sql.DuplicateEntry': {
    title: 'Trùng khóa dữ liệu (1062)',
    causes: ['Giá trị thêm/sửa vi phạm ràng buộc PRIMARY KEY hoặc UNIQUE.'],
    fixes: ['Sử dụng giá trị duy nhất hoặc dùng ON DUPLICATE KEY UPDATE.'],
  },
  'Sql.TableNotFound': {
    title: 'Không tìm thấy Table (1146)',
    causes: ['Table không tồn tại trong Schema đang chọn.'],
    fixes: ['Kiểm tra tên Table và Default Schema hiện tại.'],
  },
  'Sql.DatabaseNotFound': {
    title: 'Không tìm thấy Database / Schema (1049)',
    causes: ['Default Schema đã cấu hình không tồn tại trên máy chủ.'],
    fixes: ['Sửa lại tên Default Schema hoặc để trống.'],
  },
  'Sql.PermissionDenied': {
    title: 'Không đủ quyền SQL (1142 / 1227)',
    causes: ['Tài khoản MySQL thiếu quyền thực hiện thao tác này.'],
    fixes: ['Cấp thêm quyền (GRANT) hoặc dùng tài khoản quản trị phù hợp.'],
  },
  'Sql.LockWaitTimeout': {
    title: 'Quá thời gian chờ khóa (1205)',
    causes: ['Một transaction khác đang giữ lock lâu hơn innodb_lock_wait_timeout.'],
    fixes: ['Commit hoặc Rollback các transaction đang giữ lock rồi thử lại.'],
  },
  'Sql.Deadlock': {
    title: 'Phát hiện Deadlock (1213)',
    causes: ['Hai transaction xin khóa theo thứ tự xung đột nhau.'],
    fixes: ['Thực thi lại transaction.'],
  },
  'Sql.Interrupted': {
    title: 'Truy vấn bị ngắt (1317)',
    causes: ['Câu lệnh đã bị hủy bởi người dùng (KILL QUERY) hoặc hết timeout.'],
    fixes: ['Chạy lại câu lệnh hoặc tối ưu truy vấn nếu bị timeout.'],
  },
  'Sql.DataTruncated': {
    title: 'Dữ liệu bị cắt bớt / vượt phạm vi (1264 / 1265 / 1406)',
    causes: ['Giá trị vượt quá độ dài hoặc phạm vi kiểu dữ liệu của cột.'],
    fixes: ['Điều chỉnh giá trị đầu vào hoặc mở rộng kiểu dữ liệu cột.'],
  },
  'Sql.ForeignKeyParent': {
    title: 'Vi phạm Foreign Key (Bảng cha, 1451)',
    causes: ['Vẫn còn bản ghi ở bảng con tham chiếu tới dòng cha này.'],
    fixes: ['Xóa hoặc cập nhật các dòng ở bảng con trước.'],
  },
  'Sql.ForeignKeyChild': {
    title: 'Vi phạm Foreign Key (Bảng con, 1452)',
    causes: ['Giá trị tham chiếu ở bảng cha không tồn tại.'],
    fixes: ['Đảm bảo bản ghi cha đã tồn tại trước khi thêm/sửa bảng con.'],
  },
  'Sql.InvalidValue': {
    title: 'Giá trị không hợp lệ (1292 / 1366)',
    causes: ['Định dạng ngày/số hoặc charset không tương thích với cột.'],
    fixes: ['Kiểm tra lại định dạng giá trị hoặc character set của cột.'],
  },
  'Sql.UnknownColumn': {
    title: 'Không tìm thấy cột (1054)',
    causes: ['Tên cột không tồn tại trong bảng hoặc alias.'],
    fixes: ['Kiểm tra lại chính tả tên cột và table alias.'],
  },
  'Sql.QueryTooLarge': {
    title: 'Câu truy vấn quá lớn (1153)',
    causes: ['Kích thước câu SQL vượt quá max_allowed_packet của server.'],
    fixes: ['Chia nhỏ script thành nhiều batch hoặc tăng max_allowed_packet.'],
  },
  'Sql.ExecutionFailed': {
    title: 'Thực thi SQL thất bại',
    causes: ['Server trả về lỗi khi thực thi câu lệnh.'],
    fixes: ['Xem chi tiết mã lỗi MySQL và thông báo bên dưới.'],
  },
  'Io.NotFound': {
    title: 'Không tìm thấy tệp',
    causes: ['Đường dẫn tệp không tồn tại.'],
    fixes: ['Chọn lại tệp tồn tại trên máy.'],
  },
  'Io.PermissionDenied': {
    title: 'Không có quyền truy cập tệp',
    causes: ['Hệ điều hành từ chối quyền đọc/ghi đường dẫn này.'],
    fixes: ['Kiểm tra quyền truy cập tệp/thư mục.'],
  },
  'Io.DiskFull': {
    title: 'Ổ đĩa đã đầy',
    causes: ['Không đủ dung lượng trống trên ổ đĩa.'],
    fixes: ['Giải phóng dung lượng đĩa hoặc chọn ổ đĩa khác.'],
  },
  'Io.Failed': {
    title: 'Lỗi đọc/ghi tệp',
    causes: ['Đã xảy ra lỗi hệ thống tệp tin.'],
    fixes: ['Kiểm tra đường dẫn và thử lại.'],
  },
  'Store.Corrupted': {
    title: 'Cơ sở dữ liệu cục bộ bị hỏng',
    causes: ['Tệp SQLite lưu cấu hình của QueryForge không qua được bước kiểm tra toàn vẹn.'],
    fixes: ['Khôi phục từ tệp sao lưu .bak tự động trong thư mục dữ liệu ứng dụng.'],
  },
  'Store.MigrationFailed': {
    title: 'Nâng cấp cơ sở dữ liệu cục bộ thất bại',
    causes: ['Không thể nâng cấp schema SQLite cục bộ.'],
    fixes: ['Kiểm tra log ứng dụng và khôi phục từ bản sao lưu trước khi nâng cấp.'],
  },
  'Store.NotFound': {
    title: 'Không tìm thấy bản ghi',
    causes: ['Dữ liệu yêu cầu không còn trong bộ nhớ cục bộ.'],
    fixes: ['Làm mới lại danh sách.'],
  },
  'Store.Conflict': {
    title: 'Trùng tên / Xung đột dữ liệu',
    causes: ['Đã tồn tại mục cùng tên trong thư mục này.'],
    fixes: ['Chọn một tên khác.'],
  },
  'Store.Failed': {
    title: 'Lỗi bộ nhớ cục bộ',
    causes: ['Lỗi SQLite không mong muốn.'],
    fixes: ['Kiểm tra tệp log để biết chi tiết.'],
  },
  'Secret.KeyringUnavailable': {
    title: 'OS Keyring không khả dụng',
    causes: ['Trình quản lý mật khẩu của hệ điều hành đang bị khóa hoặc không khả dụng.'],
    fixes: ['Chuyển sang Encrypted Local Vault trong Settings > Security.'],
  },
  'Secret.VaultLocked': {
    title: 'Kho mật khẩu đang bị khóa',
    causes: ['Cần nhập Master Password để mở khóa kho mật khẩu.'],
    fixes: ['Nhập Master Password để tiếp tục.'],
  },
  'Secret.BadMasterPassword': {
    title: 'Sai Master Password',
    causes: ['Master Password không khớp để giải mã kho mật khẩu.'],
    fixes: ['Nhập lại đúng Master Password.'],
  },
  'Secret.VaultCorrupted': {
    title: 'Kho mật khẩu bị hỏng',
    causes: ['Tệp secrets.vault bị lỗi header hoặc sai mã xác thực GCM.'],
    fixes: ['Khôi phục secrets.vault từ bản sao lưu hoặc xóa để tạo lại.'],
  },
  'Secret.NotFound': {
    title: 'Không tìm thấy mật khẩu đã lưu',
    causes: ['Chưa có mật khẩu nào được lưu cho kết nối này.'],
    fixes: ['Nhập mật khẩu trực tiếp.'],
  },
  'Secret.Failed': {
    title: 'Lỗi lưu trữ mật khẩu',
    causes: ['Không thể đọc hoặc ghi mật khẩu vào keyring/vault.'],
    fixes: ['Kiểm tra quyền OS keyring hoặc cấu hình Vault.'],
  },
  'Task.Cancelled': {
    title: 'Tác vụ đã bị hủy',
    causes: ['Người dùng đã hủy tác vụ đang chạy.'],
    fixes: ['Chạy lại tác vụ nếu cần.'],
  },
  'Task.NotFound': {
    title: 'Không tìm thấy tác vụ',
    causes: ['Tác vụ nền đã kết thúc hoặc không tồn tại.'],
    fixes: ['Không cần thao tác thêm.'],
  },
  'Task.Panicked': {
    title: 'Tác vụ nền gặp sự cố đột ngột',
    causes: ['Một tác vụ nền đã dừng bất thường.'],
    fixes: ['Kiểm tra log ứng dụng và thử lại.'],
  },
  'Validation.OutOfRange': {
    title: 'Giá trị ngoài phạm vi cho phép',
    causes: ['Giá trị số nằm ngoài giới hạn hợp lệ.'],
    fixes: ['Nhập giá trị nằm trong khoảng cho phép.'],
  },
  'Validation.InvalidFormat': {
    title: 'Định dạng không hợp lệ',
    causes: ['Giá trị không đúng định dạng yêu cầu.'],
    fixes: ['Kiểm tra lại cú pháp trường thông tin.'],
  },
  'Validation.Required': {
    title: 'Thiếu trường thông tin bắt buộc',
    causes: ['Một trường bắt buộc đang bị bỏ trống.'],
    fixes: ['Điền đầy đủ các trường bắt buộc.'],
  },
  'Validation.Failed': {
    title: 'Kiểm tra dữ liệu thất bại',
    causes: ['Dữ liệu đầu vào không hợp lệ.'],
    fixes: ['Kiểm tra lại các trường được đánh dấu lỗi.'],
  },
  Internal: {
    title: 'Lỗi nội bộ',
    causes: ['Đã xảy ra lỗi không mong muốn trong ứng dụng.'],
    fixes: ['Kiểm tra thư mục log của ứng dụng để xem chi tiết.'],
  },
};
