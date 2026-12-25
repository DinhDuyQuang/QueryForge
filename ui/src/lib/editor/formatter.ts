import { format as formatSqlLib } from 'sql-formatter';
import { splitSql } from './sql-parser';

export interface FormatOptions {
  keywordCase?: 'upper' | 'lower' | 'preserve';
  tabWidth?: number;
  linesBetweenQueries?: number;
}

export interface FormatResult {
  formatted: string;
  error: string | null;
}

/**
 * Formats MySQL SQL using `sql-formatter`, preserving `DELIMITER` blocks safely (`P5-T08`).
 * Returns `{ formatted, error }`; when formatting fails, returns the original text untouched.
 */
export function formatSql(sql: string, opts: FormatOptions = {}): FormatResult {
  if (!sql.trim()) {
    return { formatted: sql, error: null };
  }

  const keywordCase = opts.keywordCase ?? 'upper';
  const tabWidth = opts.tabWidth ?? 2;
  const linesBetweenQueries = opts.linesBetweenQueries ?? 1;

  // Preserve scripts containing DELIMITER directives by leaving routine bodies untouched if needed
  if (/^\s*delimiter\s+/im.test(sql)) {
    try {
      const stmts = splitSql(sql);
      if (stmts.length === 0) return { formatted: sql, error: null };
      const outParts: string[] = [];
      for (const stmt of stmts) {
        if (
          stmt.kind === 'Create' &&
          /\b(procedure|function|trigger|event)\b/i.test(stmt.text) &&
          /\bbegin\b/i.test(stmt.text)
        ) {
          outParts.push(stmt.text.trim());
        } else {
          outParts.push(
            formatSqlLib(stmt.text, {
              language: 'mysql',
              keywordCase,
              tabWidth,
              linesBetweenQueries,
            }).trim(),
          );
        }
      }
      return { formatted: outParts.join(';\n\n') + ';', error: null };
    } catch (err) {
      return {
        formatted: sql,
        error: err instanceof Error ? err.message : String(err),
      };
    }
  }

  try {
    const formatted = formatSqlLib(sql, {
      language: 'mysql',
      keywordCase,
      tabWidth,
      linesBetweenQueries,
    });
    return { formatted, error: null };
  } catch (err) {
    return {
      formatted: sql,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}
