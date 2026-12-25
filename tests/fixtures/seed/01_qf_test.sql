-- QueryForge integration test fixture schema (idempotent for MySQL 8.0, 8.4 & MariaDB 11)

CREATE DATABASE IF NOT EXISTS `qf_test_ref`
  CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;

CREATE DATABASE IF NOT EXISTS `qf_test`
  CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;

-- 1. Reference schema table (for cross-schema FK)
CREATE TABLE IF NOT EXISTS `qf_test_ref`.`customers` (
  `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
  `customer_code` VARCHAR(32) NOT NULL,
  `full_name` VARCHAR(120) NOT NULL,
  `email` VARCHAR(180) NULL,
  `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_customers_code` (`customer_code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 2. All major MySQL data types
CREATE TABLE IF NOT EXISTS `qf_test`.`all_types` (
  `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
  `c_tinyint` TINYINT NOT NULL DEFAULT -1,
  `c_smallint` SMALLINT UNSIGNED NOT NULL DEFAULT 10,
  `c_int` INT NOT NULL DEFAULT 42,
  `c_bigint` BIGINT NOT NULL DEFAULT 9000000000,
  `c_decimal` DECIMAL(18, 4) NOT NULL DEFAULT 12345.6789,
  `c_float` FLOAT NULL,
  `c_double` DOUBLE NULL,
  `c_bit` BIT(8) NOT NULL DEFAULT b'00001010',
  `c_bool` BOOLEAN NOT NULL DEFAULT TRUE,
  `c_char` CHAR(8) NOT NULL DEFAULT 'QF',
  `c_varchar` VARCHAR(255) NOT NULL DEFAULT '',
  `c_text` TEXT NULL,
  `c_json` JSON NULL,
  `c_date` DATE NULL,
  `c_datetime` DATETIME(3) NULL,
  `c_timestamp` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
  `c_time` TIME NULL,
  `c_year` YEAR NULL,
  `c_binary` BINARY(4) NULL,
  `c_blob` BLOB NULL,
  `c_enum` ENUM('draft', 'active', 'archived') NOT NULL DEFAULT 'draft',
  `c_set` SET('read', 'write', 'admin') NOT NULL DEFAULT 'read',
  `c_geom` POINT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 3. Orders table with cross-schema FK to qf_test_ref.customers
CREATE TABLE IF NOT EXISTS `qf_test`.`orders` (
  `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
  `customer_id` BIGINT UNSIGNED NOT NULL,
  `status` ENUM('pending', 'paid', 'shipped', 'cancelled') NOT NULL DEFAULT 'pending',
  `total_amount` DECIMAL(14, 2) NOT NULL DEFAULT 0.00,
  `notes` VARCHAR(500) NULL,
  `ordered_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  KEY `idx_orders_customer_status` (`customer_id`, `status`),
  CONSTRAINT `fk_orders_customer`
    FOREIGN KEY (`customer_id`) REFERENCES `qf_test_ref`.`customers` (`id`)
    ON DELETE RESTRICT ON UPDATE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 4. Table without a Primary Key
CREATE TABLE IF NOT EXISTS `qf_test`.`no_pk_logs` (
  `log_ts` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  `level` VARCHAR(16) NOT NULL,
  `message` TEXT NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 5. Table with Unicode, spaces, and backtick in identifiers
CREATE TABLE IF NOT EXISTS `qf_test`.`bảng ``đặc biệt``` (
  `mã số` INT NOT NULL,
  `tên hiển thị` VARCHAR(120) NOT NULL,
  `col``quote` VARCHAR(64) NULL,
  PRIMARY KEY (`mã số`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 6. Nested views
CREATE OR REPLACE VIEW `qf_test`.`v_order_summary` AS
SELECT
  o.`id`,
  o.`customer_id`,
  c.`full_name`,
  o.`status`,
  o.`total_amount`,
  o.`ordered_at`
FROM `qf_test`.`orders` o
JOIN `qf_test_ref`.`customers` c ON c.`id` = o.`customer_id`;

CREATE OR REPLACE VIEW `qf_test`.`v_active_orders` AS
SELECT
  `id`,
  `customer_id`,
  `full_name`,
  `status`,
  `total_amount`
FROM `qf_test`.`v_order_summary`
WHERE `status` IN ('pending', 'paid');

-- 7. Deterministic function
DROP FUNCTION IF EXISTS `qf_test`.`fn_order_label`;
DELIMITER $$
CREATE FUNCTION `qf_test`.`fn_order_label`(p_status VARCHAR(20), p_total DECIMAL(14,2))
RETURNS VARCHAR(64)
DETERMINISTIC
BEGIN
  RETURN CONCAT(UPPER(p_status), ':', CAST(p_total AS CHAR));
END$$
DELIMITER ;

-- 8. Stored procedure with IN, OUT, INOUT and multi-result-set
DROP PROCEDURE IF EXISTS `qf_test`.`sp_customer_orders`;
DELIMITER $$
CREATE PROCEDURE `qf_test`.`sp_customer_orders`(
  IN p_customer_id BIGINT UNSIGNED,
  OUT p_order_count INT,
  INOUT p_min_total DECIMAL(14,2)
)
BEGIN
  IF p_min_total IS NULL THEN
    SET p_min_total = 0.00;
  END IF;

  SELECT COUNT(*) INTO p_order_count
  FROM `qf_test`.`orders`
  WHERE `customer_id` = p_customer_id AND `total_amount` >= p_min_total;

  SELECT `id`, `full_name`, `email`
  FROM `qf_test_ref`.`customers`
  WHERE `id` = p_customer_id;

  SELECT `id`, `status`, `total_amount`, `ordered_at`
  FROM `qf_test`.`orders`
  WHERE `customer_id` = p_customer_id AND `total_amount` >= p_min_total
  ORDER BY `id` ASC;
END$$
DELIMITER ;

-- 9. Trigger (BEFORE INSERT)
DROP TRIGGER IF EXISTS `qf_test`.`trg_orders_before_insert`;
DELIMITER $$
CREATE TRIGGER `qf_test`.`trg_orders_before_insert`
BEFORE INSERT ON `qf_test`.`orders`
FOR EACH ROW
BEGIN
  IF NEW.`total_amount` < 0 THEN
    SET NEW.`total_amount` = 0.00;
  END IF;
END$$
DELIMITER ;

-- 10. Scheduled Event (disabled by default so it doesn't mutate fixtures unexpectedly)
DROP EVENT IF EXISTS `qf_test`.`ev_cleanup_logs`;
DELIMITER $$
CREATE EVENT `qf_test`.`ev_cleanup_logs`
ON SCHEDULE EVERY 1 DAY
DISABLE
DO
BEGIN
  DELETE FROM `qf_test`.`no_pk_logs`
  WHERE `log_ts` < DATE_SUB(NOW(), INTERVAL 30 DAY);
END$$
DELIMITER ;

-- 11. Idempotent seed data
INSERT IGNORE INTO `qf_test_ref`.`customers` (`id`, `customer_code`, `full_name`, `email`) VALUES
  (1, 'CUST-001', 'Nguyen Van A', 'a.nguyen@example.com'),
  (2, 'CUST-002', 'Tran Thi B', 'b.tran@example.com'),
  (3, 'CUST-003', 'Le Van C', NULL);

INSERT IGNORE INTO `qf_test`.`orders` (`id`, `customer_id`, `status`, `total_amount`, `notes`) VALUES
  (1, 1, 'paid', 150.50, 'First order'),
  (2, 1, 'pending', 75.00, 'Second order'),
  (3, 2, 'shipped', 320.00, NULL),
  (4, 3, 'cancelled', 10.00, 'Cancelled by user');

INSERT IGNORE INTO `qf_test`.`all_types` (
  `id`, `c_varchar`, `c_text`, `c_json`, `c_date`, `c_datetime`, `c_time`, `c_year`, `c_binary`, `c_blob`, `c_geom`
) VALUES (
  1,
  'Hello QueryForge',
  'Sample multiline\ntext value',
  '{"app": "QueryForge", "version": 1}',
  '2026-12-25',
  '2026-12-25 14:30:00.123',
  '14:30:00',
  2026,
  0x51463031,
  0xDEADBEEF,
  ST_GeomFromText('POINT(10 20)')
);

INSERT IGNORE INTO `qf_test`.`bảng ``đặc biệt``` (`mã số`, `tên hiển thị`, `col``quote`) VALUES
  (1, 'Dòng tiếng Việt có dấu', 'giá trị `backtick`');
