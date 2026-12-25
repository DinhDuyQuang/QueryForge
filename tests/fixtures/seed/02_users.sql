-- Test users with different privilege levels (idempotent for MySQL 8.0, 8.4 & MariaDB 11)

CREATE USER IF NOT EXISTS 'qf_admin'@'%' IDENTIFIED BY 'qf_admin_pass';
GRANT ALL PRIVILEGES ON `qf_test`.* TO 'qf_admin'@'%' WITH GRANT OPTION;
GRANT ALL PRIVILEGES ON `qf_test_ref`.* TO 'qf_admin'@'%' WITH GRANT OPTION;

CREATE USER IF NOT EXISTS 'qf_readonly'@'%' IDENTIFIED BY 'qf_readonly_pass';
GRANT SELECT, SHOW VIEW ON `qf_test`.* TO 'qf_readonly'@'%';
GRANT SELECT, SHOW VIEW ON `qf_test_ref`.* TO 'qf_readonly'@'%';

CREATE USER IF NOT EXISTS 'qf_nopriv'@'%' IDENTIFIED BY 'qf_nopriv_pass';
REVOKE ALL PRIVILEGES, GRANT OPTION FROM 'qf_nopriv'@'%';

FLUSH PRIVILEGES;
