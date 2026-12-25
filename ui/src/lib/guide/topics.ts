/**
 * Offline EN + VI SQL Guide topics (`P10-T06`, `P10-T07`).
 * References MySQL 8.0 / 8.4 Reference Manual (display-only, zero network requests).
 */

export interface GuideExample {
  label: string;
  sql: string;
  runnableSelect: boolean;
}

export interface GuideTopic {
  id: string;
  title: { en: string; vi: string };
  keywords: readonly string[];
  statementKinds: readonly string[];
  minVersion?: string;
  summary: { en: string; vi: string };
  syntax: string;
  examples: readonly GuideExample[];
  pitfalls: { en: string; vi: string };
  performance: { en: string; vi: string };
  docsRef: string;
}

export const GUIDE_TOPICS: readonly GuideTopic[] = [
  {
    id: 'select-overview',
    title: {
      en: 'SELECT Syntax & Logical Execution Order',
      vi: 'Tổng quan SELECT & Thứ tự thực thi logic',
    },
    keywords: ['select', 'from', 'where', 'group by', 'having', 'order by', 'limit', 'distinct'],
    statementKinds: ['SELECT'],
    summary: {
      en: 'Logical evaluation order: FROM/JOIN -> WHERE -> GROUP BY -> HAVING -> SELECT/WINDOW -> DISTINCT -> ORDER BY -> LIMIT.',
      vi: 'Thứ tự xử lý logic: FROM/JOIN -> WHERE -> GROUP BY -> HAVING -> SELECT/WINDOW -> DISTINCT -> ORDER BY -> LIMIT.',
    },
    syntax:
      'SELECT [DISTINCT] cols\nFROM tbl [JOIN ...]\nWHERE cond\nGROUP BY cols [HAVING cond]\nORDER BY cols [ASC|DESC]\nLIMIT [offset,] count',
    examples: [
      {
        label: 'Filter + Sort + Limit',
        sql: 'SELECT customer_id, first_name, last_name, email\nFROM customer\nWHERE active = 1\nORDER BY last_name ASC\nLIMIT 20;',
        runnableSelect: true,
      },
    ],
    pitfalls: {
      en: 'Column aliases defined in SELECT cannot be referenced in WHERE because WHERE runs before SELECT.',
      vi: 'Alias định nghĩa ở SELECT không dùng được trong WHERE vì WHERE chạy trước SELECT.',
    },
    performance: {
      en: 'Avoid SELECT * when tables have TEXT/BLOB columns; prefer keyset pagination over large OFFSET.',
      vi: 'Tránh SELECT * khi bảng có cột TEXT/BLOB; ưu tiên keyset pagination thay cho OFFSET lớn.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: SELECT Statement (dev.mysql.com/doc/refman/8.0/en/select.html)',
  },
  {
    id: 'joins-window-cte',
    title: {
      en: 'JOINs, Window Functions & CTEs',
      vi: 'JOIN, Window Functions & CTE (WITH)',
    },
    keywords: [
      'join',
      'inner join',
      'left join',
      'over',
      'partition by',
      'with',
      'recursive',
      'cte',
    ],
    statementKinds: ['SELECT'],
    minVersion: '8.0',
    summary: {
      en: 'Combine tables with INNER/LEFT JOIN, compute row-level analytics with OVER(), and structure complex queries with WITH CTEs.',
      vi: 'Kết hợp bảng bằng INNER/LEFT JOIN, tính toán theo cửa sổ với OVER(), và tách truy vấn phức tạp bằng WITH CTE.',
    },
    syntax:
      'WITH cte AS (SELECT ...)\nSELECT col, ROW_NUMBER() OVER (PARTITION BY grp ORDER BY val DESC) AS rn\nFROM a INNER JOIN b ON a.id = b.a_id;',
    examples: [
      {
        label: 'CTE + Window Rank',
        sql: 'WITH rental_counts AS (\n  SELECT customer_id, COUNT(*) AS total\n  FROM rental\n  GROUP BY customer_id\n)\nSELECT customer_id, total, RANK() OVER (ORDER BY total DESC) AS rnk\nFROM rental_counts\nLIMIT 10;',
        runnableSelect: true,
      },
    ],
    pitfalls: {
      en: 'Putting a right-table filter in WHERE turns a LEFT JOIN into an INNER JOIN; place it in ON instead.',
      vi: 'Đặt điều kiện lọc bảng phải vào WHERE sẽ biến LEFT JOIN thành INNER JOIN; hãy đặt trong ON.',
    },
    performance: {
      en: 'Ensure join columns have matching types/collations and indexes.',
      vi: 'Đảm bảo cột JOIN có cùng kiểu dữ liệu/collation và có index.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: WITH (Common Table Expressions) & Window Functions',
  },
  {
    id: 'nested-queries',
    title: {
      en: 'Nested Queries (Scalar, IN/EXISTS, Correlated, LATERAL)',
      vi: 'Truy vấn lồng (Scalar, IN/EXISTS, Correlated, LATERAL)',
    },
    keywords: ['subquery', 'exists', 'in', 'any', 'all', 'lateral', 'derived'],
    statementKinds: ['SELECT'],
    minVersion: '8.0.14',
    summary: {
      en: 'Use scalar subqueries for single values, EXISTS for semi-joins, derived tables in FROM, and LATERAL (8.0.14+) for per-row derived tables.',
      vi: 'Dùng scalar subquery cho 1 giá trị, EXISTS cho kiểm tra tồn tại, derived table trong FROM, và LATERAL (8.0.14+) để tham chiếu bảng ngoài.',
    },
    syntax:
      'SELECT * FROM a\nWHERE EXISTS (SELECT 1 FROM b WHERE b.a_id = a.id);\n\nSELECT a.*, top_b.*\nFROM a, LATERAL (SELECT * FROM b WHERE b.a_id = a.id ORDER BY b.id DESC LIMIT 1) AS top_b;',
    examples: [
      {
        label: 'EXISTS Semi-Join',
        sql: 'SELECT c.customer_id, c.first_name\nFROM customer c\nWHERE EXISTS (\n  SELECT 1 FROM payment p WHERE p.customer_id = c.customer_id AND p.amount > 10\n)\nLIMIT 20;',
        runnableSelect: true,
      },
    ],
    pitfalls: {
      en: 'NOT IN returns 0 rows if the subquery yields any NULL value! Prefer NOT EXISTS.',
      vi: 'NOT IN sẽ trả về 0 dòng nếu subquery có bất kỳ giá trị NULL nào! Hãy dùng NOT EXISTS.',
    },
    performance: {
      en: 'Correlated subqueries in SELECT list execute per outer row; rewrite as JOIN or derived table when possible.',
      vi: 'Correlated subquery trong SELECT chạy lặp theo từng dòng ngoài; nên viết lại thành JOIN.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: Subqueries & Lateral Derived Tables',
  },
  {
    id: 'insert-variants',
    title: {
      en: 'INSERT Variants (Multi-row, SELECT, ON DUPLICATE KEY, REPLACE)',
      vi: 'Các dạng INSERT (Nhiều dòng, SELECT, ON DUPLICATE KEY, REPLACE)',
    },
    keywords: ['insert', 'into', 'values', 'on duplicate key update', 'replace', 'ignore'],
    statementKinds: ['INSERT', 'REPLACE'],
    minVersion: '8.0.19',
    summary: {
      en: 'Insert batches with multi-row VALUES, copy with INSERT...SELECT, upsert with ON DUPLICATE KEY UPDATE (8.0.19+ AS new_row alias), or REPLACE.',
      vi: 'Chèn nhiều dòng với VALUES, sao chép bằng INSERT...SELECT, upsert với ON DUPLICATE KEY UPDATE (alias AS new_row từ 8.0.19+), hoặc REPLACE.',
    },
    syntax:
      "INSERT INTO tbl (a, b) VALUES (1, 'x'), (2, 'y') AS new_row\nON DUPLICATE KEY UPDATE b = new_row.b;",
    examples: [
      {
        label: 'Upsert with 8.0.19+ Row Alias',
        sql: "INSERT INTO app_settings (k, v) VALUES ('theme', 'dark') AS new_val\nON DUPLICATE KEY UPDATE v = new_val.v;",
        runnableSelect: false,
      },
    ],
    pitfalls: {
      en: 'REPLACE deletes and re-inserts conflicting rows (triggering DELETE+INSERT triggers and changing AUTO_INCREMENT). VALUES() in ON DUPLICATE KEY is deprecated in 8.0.20+.',
      vi: 'REPLACE xóa rồi chèn lại dòng trùng (kích hoạt trigger DELETE+INSERT). Hàm VALUES() trong ON DUPLICATE KEY bị deprecated từ 8.0.20+.',
    },
    performance: {
      en: 'Batch 500–2,000 rows per INSERT inside a single transaction for maximum throughput.',
      vi: 'Gộp 500–2.000 dòng mỗi INSERT trong một transaction để đạt tốc độ cao nhất.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: INSERT Statement & ON DUPLICATE KEY UPDATE',
  },
  {
    id: 'update-variants',
    title: {
      en: 'UPDATE Variants (Single, Multi-table JOIN, ORDER BY/LIMIT, DEFAULT)',
      vi: 'Các dạng UPDATE (Đơn bảng, JOIN nhiều bảng, ORDER BY/LIMIT, DEFAULT)',
    },
    keywords: ['update', 'set', 'default', 'safe updates', 'order by'],
    statementKinds: ['UPDATE'],
    summary: {
      en: 'Update single tables with WHERE/ORDER BY/LIMIT, join multiple tables in UPDATE ... JOIN ... SET, or reset columns with SET col = DEFAULT.',
      vi: 'Cập nhật 1 bảng với WHERE/ORDER BY/LIMIT, cập nhật liên kết với UPDATE ... JOIN ... SET, hoặc đặt lại mặc định với SET col = DEFAULT.',
    },
    syntax:
      "UPDATE orders o\nINNER JOIN customers c ON o.customer_id = c.customer_id\nSET o.status = 'vip'\nWHERE c.tier = 'gold';",
    examples: [
      {
        label: 'Update with JOIN',
        sql: 'UPDATE orders o\nINNER JOIN customers c ON o.customer_id = c.id\nSET o.priority = 1\nWHERE c.vip = 1;',
        runnableSelect: false,
      },
    ],
    pitfalls: {
      en: 'With sql_safe_updates=1, UPDATE without a KEY column in WHERE or LIMIT fails. Multi-table UPDATE does not allow ORDER BY or LIMIT.',
      vi: 'Khi bật sql_safe_updates=1, UPDATE thiếu cột khóa trong WHERE hoặc thiếu LIMIT sẽ báo lỗi. UPDATE nhiều bảng không hỗ trợ ORDER BY/LIMIT.',
    },
    performance: {
      en: 'Chunk large updates with LIMIT inside a loop to avoid long InnoDB row locks and undo log bloat.',
      vi: 'Chia nhỏ UPDATE lớn theo LIMIT để tránh khóa dòng InnoDB lâu và phình undo log.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: UPDATE Statement',
  },
  {
    id: 'delete-variants',
    title: {
      en: 'DELETE Variants vs TRUNCATE',
      vi: 'Các dạng DELETE & So sánh TRUNCATE',
    },
    keywords: ['delete', 'truncate', 'from', 'using'],
    statementKinds: ['DELETE', 'TRUNCATE'],
    summary: {
      en: 'Remove rows selectively with DELETE FROM ... WHERE/ORDER BY/LIMIT or multi-table DELETE t1 FROM t1 JOIN t2; wipe whole tables fast with TRUNCATE.',
      vi: 'Xóa có điều kiện với DELETE FROM ... WHERE/LIMIT hoặc xóa nhiều bảng DELETE t1 FROM t1 JOIN t2; làm sạch toàn bảng nhanh với TRUNCATE.',
    },
    syntax:
      'DELETE t1 FROM t1 INNER JOIN t2 ON t1.id = t2.t1_id WHERE t2.expired = 1;\nTRUNCATE TABLE temp_logs;',
    examples: [
      {
        label: 'Chunked DELETE',
        sql: "DELETE FROM audit_logs\nWHERE created_at < '2025-01-01'\nORDER BY id ASC\nLIMIT 5000;",
        runnableSelect: false,
      },
    ],
    pitfalls: {
      en: 'TRUNCATE is DDL (implicitly commits, resets AUTO_INCREMENT, cannot be rolled back, ignores ON DELETE triggers).',
      vi: 'TRUNCATE là DDL (tự commit, reset AUTO_INCREMENT, không thể ROLLBACK, không chạy trigger ON DELETE).',
    },
    performance: {
      en: 'Always delete large historical tables in indexed batches with LIMIT.',
      vi: 'Luôn xóa dữ liệu lịch sử lớn theo từng lô có LIMIT và index.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: DELETE & TRUNCATE TABLE Statements',
  },
  {
    id: 'transactions-indexes-types',
    title: {
      en: 'Transactions, Indexes & Data Types',
      vi: 'Transactions, Indexes & Kiểu dữ liệu',
    },
    keywords: [
      'begin',
      'commit',
      'rollback',
      'index',
      'create index',
      'decimal',
      'datetime',
      'json',
    ],
    statementKinds: ['OTHER'],
    summary: {
      en: 'Wrap multi-step writes in START TRANSACTION / COMMIT; design composite B-tree indexes (equality -> range -> sort); choose exact types (DECIMAL for money, DATETIME(6)).',
      vi: 'Gom thao tác ghi trong START TRANSACTION / COMMIT; thiết kế composite index (bằng -> khoảng -> sắp xếp); dùng đúng kiểu (DECIMAL cho tiền tệ, DATETIME(6)).',
    },
    syntax:
      'START TRANSACTION;\nUPDATE accounts SET balance = balance - 100 WHERE id = 1;\nUPDATE accounts SET balance = balance + 100 WHERE id = 2;\nCOMMIT;',
    examples: [
      {
        label: 'Composite Index Order',
        sql: 'ALTER TABLE orders ADD INDEX idx_cust_status_created (customer_id, status, created_at);',
        runnableSelect: false,
      },
    ],
    pitfalls: {
      en: 'DDL statements (CREATE/ALTER/DROP/TRUNCATE) cause an implicit COMMIT in MySQL.',
      vi: 'Các câu DDL (CREATE/ALTER/DROP/TRUNCATE) tự động COMMIT transaction hiện tại trong MySQL.',
    },
    performance: {
      en: 'Keep transactions short to minimize lock contention and MVCC history list length.',
      vi: 'Giữ transaction ngắn gọn để tránh tranh chấp khóa và phình MVCC history list.',
    },
    docsRef: 'MySQL 8.0 Ref Manual: InnoDB Locking, Transactions & B-Tree Indexes',
  },
];
