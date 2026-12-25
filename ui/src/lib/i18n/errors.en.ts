import type { ErrorCode } from '../ipc/bindings/ErrorCode';

export interface ErrorExplanation {
  title: string;
  causes: readonly string[];
  fixes: readonly string[];
}

export const ERROR_CATALOG_EN: Record<ErrorCode, ErrorExplanation> = {
  'Conn.Refused': {
    title: 'Connection Refused',
    causes: [
      'MySQL or SSH service is not running on the target host and port.',
      'Server bind-address is restricted to 127.0.0.1 while connecting remotely.',
      'Local or network firewall is blocking the port.',
    ],
    fixes: [
      'Verify the MySQL/SSH service is running and listening on the configured port.',
      'Check bind-address in my.cnf or use an SSH tunnel if MySQL only listens locally.',
      'Ensure firewall rules allow inbound TCP traffic on the target port.',
    ],
  },
  'Conn.Timeout': {
    title: 'Connection Timed Out',
    causes: [
      'Target IP address or hostname is unreachable or packets are silently dropped.',
      'Security group or firewall is dropping SYN packets.',
      'High network latency or VPN is disconnected.',
    ],
    fixes: [
      'Verify the hostname/IP and port are correct.',
      'Confirm VPN or corporate network access is active.',
      'Check cloud security groups or firewall rules.',
    ],
  },
  'Conn.HostUnreachable': {
    title: 'Host Unreachable / DNS Failed',
    causes: [
      'Hostname could not be resolved via DNS.',
      'No network route to the target IP address.',
    ],
    fixes: [
      'Check the hostname spelling or use the server IP address.',
      'Verify DNS resolution and network connectivity.',
    ],
  },
  'Conn.Lost': {
    title: 'Connection Lost',
    causes: [
      'Network link or SSH tunnel dropped.',
      'MySQL server closed the connection (wait_timeout or KILL).',
    ],
    fixes: [
      'Reconnect to the server and re-run the statement.',
      'If inside a transaction, verify uncommitted changes were rolled back.',
    ],
  },
  'Conn.ServerGoneAway': {
    title: 'MySQL Server Has Gone Away (2006)',
    causes: [
      'Idle connection exceeded MySQL wait_timeout.',
      'Packet exceeded max_allowed_packet.',
      'Server restarted or crashed.',
    ],
    fixes: [
      'Reconnect to open a fresh session.',
      'Increase max_allowed_packet or split large statements.',
    ],
  },
  'Conn.PoolExhausted': {
    title: 'Too Many Connections (1040)',
    causes: ['MySQL reached max_connections limit.'],
    fixes: ['Close unused sessions or ask a DBA to increase max_connections.'],
  },
  'Conn.AlreadyOpen': {
    title: 'Connection Already Open',
    causes: ['An active session for this profile is already open.'],
    fixes: ['Use the existing session or disconnect it first.'],
  },
  'Conn.NotFound': {
    title: 'Connection Not Found',
    causes: ['The connection or session ID no longer exists.'],
    fixes: ['Refresh the connection list and try again.'],
  },
  'Ssh.AuthFailed': {
    title: 'SSH Authentication Failed',
    causes: [
      'Incorrect SSH username or password.',
      'Public key is not listed in ~/.ssh/authorized_keys on the SSH server.',
      'SSH server disables password or key algorithm.',
    ],
    fixes: [
      'Verify SSH username, password, or private key file.',
      'Confirm the matching public key is in ~/.ssh/authorized_keys.',
    ],
  },
  'Ssh.HostKeyMismatch': {
    title: 'SSH Host Key Mismatch (Security Warning)',
    causes: [
      'The SSH server presented a different host key than previously trusted.',
      'Server was reinstalled, or a Man-in-the-Middle (MITM) attack may be occurring.',
    ],
    fixes: [
      'Do NOT proceed unless you verified the new fingerprint with your server administrator.',
      'If the server was legitimately rebuilt, remove or update the old host key.',
    ],
  },
  'Ssh.HostKeyUnknown': {
    title: 'Unknown SSH Host Key',
    causes: ['First time connecting to this SSH server (TOFU verification required).'],
    fixes: ['Verify the SHA-256 fingerprint and click Trust to save it to known_hosts.'],
  },
  'Ssh.ChannelFailed': {
    title: 'SSH Port Forwarding Failed',
    causes: [
      'SSH server has AllowTcpForwarding no configured.',
      'Target MySQL host:port is unreachable from the SSH server.',
    ],
    fixes: [
      'Enable AllowTcpForwarding yes in /etc/ssh/sshd_config.',
      'Check the MySQL host/port as seen from inside the SSH server (e.g., 127.0.0.1:3306).',
    ],
  },
  'Ssh.KeyInvalid': {
    title: 'Invalid SSH Private Key',
    causes: ['Key file format is unsupported or corrupted.'],
    fixes: ['Use an OpenSSH or PEM private key (Ed25519, ECDSA, or RSA).'],
  },
  'Ssh.PassphraseRequired': {
    title: 'SSH Key Passphrase Required',
    causes: ['The private key is encrypted and requires a passphrase (or passphrase was wrong).'],
    fixes: ['Select "Key File + Passphrase" and enter the correct passphrase.'],
  },
  'Ssh.TunnelClosed': {
    title: 'SSH Tunnel Closed',
    causes: ['The SSH transport closed unexpectedly.'],
    fixes: ['Reconnect the session to re-establish the tunnel.'],
  },
  'Tls.HandshakeFailed': {
    title: 'TLS Handshake Failed',
    causes: [
      'Server does not support TLS or requires TLS (require_secure_transport=ON).',
      'TLS protocol/cipher mismatch.',
    ],
    fixes: [
      'Switch SSL Mode to Required (if server mandates TLS) or Disabled (if server has no TLS).',
    ],
  },
  'Tls.CertInvalid': {
    title: 'Invalid or Untrusted TLS Certificate',
    causes: [
      'Server uses a self-signed certificate without a matching CA file.',
      'Certificate hostname does not match the connection host (VerifyIdentity).',
    ],
    fixes: [
      'Provide the server CA certificate PEM file in the SSL tab.',
      'Use VerifyCA instead of VerifyIdentity if hostname differs, or Preferred/Required for self-signed dev servers.',
    ],
  },
  'Tls.CaNotFound': {
    title: 'CA Certificate File Not Found',
    causes: ['The configured CA certificate path does not exist or cannot be read.'],
    fixes: ['Select a valid readable PEM file in the SSL tab.'],
  },
  'Auth.AccessDenied': {
    title: 'Access Denied (1045 / 1130)',
    causes: [
      'Incorrect username or password.',
      "MySQL user is not granted access from this client host ('user'@'host').",
    ],
    fixes: [
      'Re-enter the MySQL username and password.',
      "Verify user host grants in MySQL (e.g. 'user'@'%' or 'user'@'127.0.0.1' via SSH).",
    ],
  },
  'Auth.PluginUnsupported': {
    title: 'Unsupported Authentication Plugin (2059 / 1251)',
    causes: ['Server requests an authentication plugin not supported by the client.'],
    fixes: ['Use caching_sha2_password or mysql_native_password on the MySQL user.'],
  },
  'Auth.PasswordExpired': {
    title: 'Password Expired (1820)',
    causes: ['The MySQL account password has expired and must be rotated.'],
    fixes: ['Reset the user password using ALTER USER ... IDENTIFIED BY ...'],
  },
  'Sql.Syntax': {
    title: 'SQL Syntax Error (1064)',
    causes: ['Invalid SQL grammar, missing quotes, or reserved keyword used unquoted.'],
    fixes: ['Check the SQL statement near the reported token or wrap identifiers in backticks.'],
  },
  'Sql.DuplicateEntry': {
    title: 'Duplicate Entry (1062)',
    causes: ['Inserted or updated value violates a PRIMARY KEY or UNIQUE constraint.'],
    fixes: ['Use a unique key value or ON DUPLICATE KEY UPDATE.'],
  },
  'Sql.TableNotFound': {
    title: 'Table Not Found (1146)',
    causes: ['Referenced table does not exist in the selected schema.'],
    fixes: ['Check the table name and current default schema.'],
  },
  'Sql.DatabaseNotFound': {
    title: 'Unknown Database / Schema (1049)',
    causes: ['The configured default schema does not exist on the server.'],
    fixes: ['Correct the Default Schema name or leave it blank.'],
  },
  'Sql.PermissionDenied': {
    title: 'SQL Permission Denied (1142 / 1227)',
    causes: ['The MySQL user lacks the required privilege for this statement.'],
    fixes: ['Grant the necessary privilege or connect with an administrative account.'],
  },
  'Sql.LockWaitTimeout': {
    title: 'Lock Wait Timeout (1205)',
    causes: ['Another transaction held a row/table lock longer than innodb_lock_wait_timeout.'],
    fixes: ['Commit or roll back blocking transactions and retry.'],
  },
  'Sql.Deadlock': {
    title: 'Deadlock Detected (1213)',
    causes: ['Two transactions acquired locks in conflicting order.'],
    fixes: ['Retry the transaction.'],
  },
  'Sql.Interrupted': {
    title: 'Query Interrupted (1317)',
    causes: ['Query was cancelled by user (KILL QUERY) or statement timeout.'],
    fixes: ['Re-run the query or optimize it if it timed out.'],
  },
  'Sql.DataTruncated': {
    title: 'Data Truncated / Out of Range (1264 / 1265 / 1406)',
    causes: ['Value exceeds column length or numeric range.'],
    fixes: ['Adjust the input value or widen the column type.'],
  },
  'Sql.ForeignKeyParent': {
    title: 'Foreign Key Constraint Fails (Parent, 1451)',
    causes: ['Child rows still reference this parent row.'],
    fixes: ['Delete or update child rows first.'],
  },
  'Sql.ForeignKeyChild': {
    title: 'Foreign Key Constraint Fails (Child, 1452)',
    causes: ['Referenced parent key does not exist.'],
    fixes: ['Ensure the parent row exists before inserting/updating the child row.'],
  },
  'Sql.InvalidValue': {
    title: 'Invalid Value (1292 / 1366)',
    causes: ['Value format or charset is incompatible with the target column.'],
    fixes: ['Check date/numeric format or column character set.'],
  },
  'Sql.UnknownColumn': {
    title: 'Unknown Column (1054)',
    causes: ['Column name does not exist in the table or alias.'],
    fixes: ['Verify column spelling and table aliases.'],
  },
  'Sql.QueryTooLarge': {
    title: 'Query Too Large (1153)',
    causes: ['Statement size exceeds server max_allowed_packet.'],
    fixes: ['Split the script into smaller batches or increase max_allowed_packet.'],
  },
  'Sql.ExecutionFailed': {
    title: 'SQL Execution Failed',
    causes: ['Server returned an error while executing the statement.'],
    fixes: ['Inspect the MySQL error code and message details below.'],
  },
  'Io.NotFound': {
    title: 'File Not Found',
    causes: ['The selected file path does not exist.'],
    fixes: ['Choose an existing file.'],
  },
  'Io.PermissionDenied': {
    title: 'File Permission Denied',
    causes: ['OS denied read/write access to the path.'],
    fixes: ['Check file permissions and ownership.'],
  },
  'Io.DiskFull': {
    title: 'Disk Full',
    causes: ['Insufficient free disk space.'],
    fixes: ['Free disk space or choose another target drive.'],
  },
  'Io.Failed': {
    title: 'File I/O Error',
    causes: ['An OS file system error occurred.'],
    fixes: ['Verify the path is accessible and retry.'],
  },
  'Store.Corrupted': {
    title: 'Local Store Corrupted',
    causes: ['QueryForge local SQLite database failed integrity check.'],
    fixes: ['Restore from the automatic .bak backup in the app data directory.'],
  },
  'Store.MigrationFailed': {
    title: 'Local Store Migration Failed',
    causes: ['Failed to upgrade local SQLite schema.'],
    fixes: ['Check logs and restore from the pre-migration backup if needed.'],
  },
  'Store.NotFound': {
    title: 'Record Not Found',
    causes: ['Requested item does not exist in local storage.'],
    fixes: ['Refresh the view.'],
  },
  'Store.Conflict': {
    title: 'Duplicate Name / Conflict',
    causes: ['An item with the same name already exists in this folder.'],
    fixes: ['Choose a unique name.'],
  },
  'Store.Failed': {
    title: 'Local Store Error',
    causes: ['Unexpected SQLite error.'],
    fixes: ['Check application logs for details.'],
  },
  'Secret.KeyringUnavailable': {
    title: 'OS Keyring Unavailable',
    causes: ['System credential manager is locked or unavailable.'],
    fixes: ['Switch to the Encrypted Local Vault in Settings > Security.'],
  },
  'Secret.VaultLocked': {
    title: 'Encrypted Vault Locked',
    causes: ['Master password is required to unlock stored credentials.'],
    fixes: ['Enter your master password to unlock the vault.'],
  },
  'Secret.BadMasterPassword': {
    title: 'Incorrect Master Password',
    causes: ['The entered master password did not decrypt the vault.'],
    fixes: ['Re-enter the correct master password.'],
  },
  'Secret.VaultCorrupted': {
    title: 'Secret Vault Corrupted',
    causes: ['secrets.vault header or ciphertext integrity check failed.'],
    fixes: ['Restore secrets.vault from backup or reset stored credentials.'],
  },
  'Secret.NotFound': {
    title: 'Stored Credential Not Found',
    causes: ['No password is stored for this connection.'],
    fixes: ['Enter the password manually.'],
  },
  'Secret.Failed': {
    title: 'Credential Storage Error',
    causes: ['Failed to read or write credentials.'],
    fixes: ['Check OS keyring permissions or vault settings.'],
  },
  'Task.Cancelled': {
    title: 'Operation Cancelled',
    causes: ['The task was cancelled by the user.'],
    fixes: ['Retry the operation if needed.'],
  },
  'Task.NotFound': {
    title: 'Task Not Found',
    causes: ['The background task already finished or does not exist.'],
    fixes: ['No action required.'],
  },
  'Task.Panicked': {
    title: 'Background Task Failed Unexpectedly',
    causes: ['An unexpected panic occurred in a worker task.'],
    fixes: ['Check application logs and retry.'],
  },
  'Validation.OutOfRange': {
    title: 'Value Out of Range',
    causes: ['Numeric value is outside allowed bounds.'],
    fixes: ['Enter a value within the valid range.'],
  },
  'Validation.InvalidFormat': {
    title: 'Invalid Format',
    causes: ['Field value does not match the expected format.'],
    fixes: ['Check the field syntax and try again.'],
  },
  'Validation.Required': {
    title: 'Required Field Missing',
    causes: ['A mandatory field was left empty.'],
    fixes: ['Fill in all required fields.'],
  },
  'Validation.Failed': {
    title: 'Validation Failed',
    causes: ['Input failed validation rules.'],
    fixes: ['Review the highlighted field and correct it.'],
  },
  Internal: {
    title: 'Internal Error',
    causes: ['An unexpected internal error occurred.'],
    fixes: ['Check the application log directory for diagnostic details.'],
  },
};
