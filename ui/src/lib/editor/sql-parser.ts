/**
 * Zero-IPC `DELIMITER`-aware MySQL statement splitter, cursor statement finder,
 * and completion context analyzer (`P5-T03`, `P5-T09`).
 * Mirrors `crates/qf-sql` semantics using UTF-16 code unit offsets (matching CodeMirror 6).
 */

export type StatementKind =
  | 'Select'
  | 'Insert'
  | 'Update'
  | 'Delete'
  | 'Replace'
  | 'Create'
  | 'Alter'
  | 'Drop'
  | 'Truncate'
  | 'Call'
  | 'Show'
  | 'Explain'
  | 'Describe'
  | 'Use'
  | 'Set'
  | 'Grant'
  | 'Revoke'
  | 'Transaction'
  | 'Other';

export interface ParsedStatement {
  start: number;
  end: number;
  text: string;
  kind: StatementKind;
}

export interface TableRef {
  schema: string | null;
  table: string;
  alias: string | null;
}

export type CompletionScope =
  | { type: 'Table'; schemaPrefix: string | null }
  | { type: 'Column'; qualifier: string | null; tablesInScope: TableRef[] }
  | { type: 'Schema' }
  | { type: 'Routine' }
  | { type: 'General'; tablesInScope: TableRef[] };

export interface SqlContext {
  scope: CompletionScope;
  prefix: string;
  replaceStart: number;
  replaceEnd: number;
}

type TokenKind =
  | 'Keyword'
  | 'Ident'
  | 'QuotedIdent'
  | 'String'
  | 'Number'
  | 'Comment'
  | 'VersionComment'
  | 'Operator'
  | 'Delimiter'
  | 'Whitespace'
  | 'Punctuation';

interface Token {
  kind: TokenKind;
  start: number;
  end: number;
  text: string;
}

const KEYWORDS = new Set([
  'SELECT',
  'FROM',
  'WHERE',
  'JOIN',
  'INNER',
  'LEFT',
  'RIGHT',
  'CROSS',
  'FULL',
  'OUTER',
  'NATURAL',
  'STRAIGHT_JOIN',
  'ON',
  'USING',
  'GROUP',
  'ORDER',
  'BY',
  'HAVING',
  'LIMIT',
  'OFFSET',
  'UNION',
  'ALL',
  'DISTINCT',
  'AS',
  'AND',
  'OR',
  'NOT',
  'IN',
  'IS',
  'NULL',
  'TRUE',
  'FALSE',
  'LIKE',
  'REGEXP',
  'BETWEEN',
  'EXISTS',
  'CASE',
  'WHEN',
  'THEN',
  'ELSE',
  'END',
  'INSERT',
  'INTO',
  'VALUES',
  'UPDATE',
  'SET',
  'DELETE',
  'REPLACE',
  'CREATE',
  'ALTER',
  'DROP',
  'TRUNCATE',
  'TABLE',
  'VIEW',
  'PROCEDURE',
  'FUNCTION',
  'TRIGGER',
  'EVENT',
  'DATABASE',
  'SCHEMA',
  'USE',
  'CALL',
  'SHOW',
  'EXPLAIN',
  'DESCRIBE',
  'DESC',
  'BEGIN',
  'START',
  'TRANSACTION',
  'COMMIT',
  'ROLLBACK',
  'WITH',
  'RECURSIVE',
  'FOR',
  'LOCK',
  'SHARE',
  'WINDOW',
  'RETURNING',
]);

function isWs(ch: string): boolean {
  return ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r';
}

function isWordChar(ch: string): boolean {
  if (!ch) return false;
  const code = ch.charCodeAt(0);
  return (
    (code >= 48 && code <= 57) ||
    (code >= 65 && code <= 90) ||
    (code >= 97 && code <= 122) ||
    code === 95 ||
    code === 36 ||
    code >= 128
  );
}

function isAtLineStart(input: string, pos: number): boolean {
  if (pos === 0) return true;
  const prev = input.charAt(pos - 1);
  return prev === '\n' || prev === '\r';
}

function parseDelimiterDirective(
  input: string,
  pos: number,
): { delim: string; lineEnd: number } | null {
  let lineEnd = input.indexOf('\n', pos);
  if (lineEnd === -1) lineEnd = input.length;
  else lineEnd += 1;

  const line = input.slice(pos, lineEnd).trim();
  if (line.length < 10) return null;
  if (!/^delimiter\s+/i.test(line)) return null;
  const rest = line.replace(/^delimiter\s+/i, '').trim();
  const delim = rest.split(/\s+/)[0];
  if (!delim) return null;
  return { delim, lineEnd };
}

function classifyFirstWord(word: string | null): StatementKind {
  switch (word?.toUpperCase()) {
    case 'SELECT':
    case 'WITH':
      return 'Select';
    case 'INSERT':
      return 'Insert';
    case 'UPDATE':
      return 'Update';
    case 'DELETE':
      return 'Delete';
    case 'REPLACE':
      return 'Replace';
    case 'CREATE':
      return 'Create';
    case 'ALTER':
      return 'Alter';
    case 'DROP':
      return 'Drop';
    case 'TRUNCATE':
      return 'Truncate';
    case 'CALL':
      return 'Call';
    case 'SHOW':
      return 'Show';
    case 'EXPLAIN':
      return 'Explain';
    case 'DESCRIBE':
    case 'DESC':
      return 'Describe';
    case 'USE':
      return 'Use';
    case 'SET':
      return 'Set';
    case 'GRANT':
      return 'Grant';
    case 'REVOKE':
      return 'Revoke';
    case 'BEGIN':
    case 'START':
    case 'COMMIT':
    case 'ROLLBACK':
    case 'SAVEPOINT':
    case 'RELEASE':
    case 'XA':
      return 'Transaction';
    default:
      return 'Other';
  }
}

function nextToken(input: string, pos: number, delimiter: string): Token {
  const ch = input.charAt(pos);
  const len = input.length;

  if (isWs(ch)) {
    let end = pos + 1;
    while (end < len && isWs(input.charAt(end))) end++;
    return { kind: 'Whitespace', start: pos, end, text: input.slice(pos, end) };
  }

  if (delimiter && input.startsWith(delimiter, pos)) {
    const end = pos + delimiter.length;
    return { kind: 'Delimiter', start: pos, end, text: delimiter };
  }

  if (ch === '#') {
    let end = input.indexOf('\n', pos);
    if (end === -1) end = len;
    return { kind: 'Comment', start: pos, end, text: input.slice(pos, end) };
  }

  if (
    ch === '-' &&
    input.charAt(pos + 1) === '-' &&
    (pos + 2 >= len || isWs(input.charAt(pos + 2)))
  ) {
    let end = input.indexOf('\n', pos);
    if (end === -1) end = len;
    return { kind: 'Comment', start: pos, end, text: input.slice(pos, end) };
  }

  if (ch === '/' && input.charAt(pos + 1) === '*') {
    const isVer = input.charAt(pos + 2) === '!';
    const closeIdx = input.indexOf('*/', pos + 2);
    const end = closeIdx === -1 ? len : closeIdx + 2;
    return {
      kind: isVer ? 'VersionComment' : 'Comment',
      start: pos,
      end,
      text: input.slice(pos, end),
    };
  }

  if (ch === "'" || ch === '"') {
    const quote = ch;
    let end = pos + 1;
    while (end < len) {
      const c = input.charAt(end);
      if (c === '\\') {
        end += 2;
        continue;
      }
      if (c === quote) {
        if (input.charAt(end + 1) === quote) {
          end += 2;
          continue;
        }
        end++;
        break;
      }
      end++;
    }
    return { kind: 'String', start: pos, end: Math.min(end, len), text: input.slice(pos, end) };
  }

  if (ch === '`') {
    let end = pos + 1;
    while (end < len) {
      if (input.charAt(end) === '`') {
        if (input.charAt(end + 1) === '`') {
          end += 2;
          continue;
        }
        end++;
        break;
      }
      end++;
    }
    return {
      kind: 'QuotedIdent',
      start: pos,
      end: Math.min(end, len),
      text: input.slice(pos, end),
    };
  }

  if (ch >= '0' && ch <= '9') {
    let end = pos + 1;
    while (end < len && /[0-9a-fA-FxX_.]/.test(input.charAt(end))) end++;
    return { kind: 'Number', start: pos, end, text: input.slice(pos, end) };
  }

  if (ch === '(' || ch === ')' || ch === ',' || ch === '.' || ch === ';') {
    return { kind: 'Punctuation', start: pos, end: pos + 1, text: ch };
  }

  if (isWordChar(ch)) {
    let end = pos + 1;
    while (
      end < len &&
      isWordChar(input.charAt(end)) &&
      !(delimiter && input.startsWith(delimiter, end))
    ) {
      end++;
    }
    const text = input.slice(pos, end);
    const kind: TokenKind = KEYWORDS.has(text.toUpperCase()) ? 'Keyword' : 'Ident';
    return { kind, start: pos, end, text };
  }

  return { kind: 'Operator', start: pos, end: pos + 1, text: ch };
}

/**
 * Splits a SQL script into statements, honoring `DELIMITER` directives.
 */
export function splitSql(input: string): ParsedStatement[] {
  const out: ParsedStatement[] = [];
  let delimiter = ';';
  let pos = 0;
  let stmtStart: number | null = null;
  let stmtEnd = 0;
  let firstWord: string | null = null;

  while (pos < input.length) {
    if (stmtStart === null && isAtLineStart(input, pos)) {
      const directive = parseDelimiterDirective(input, pos);
      if (directive) {
        delimiter = directive.delim;
        pos = directive.lineEnd;
        continue;
      }
    }

    const tok = nextToken(input, pos, delimiter);
    pos = tok.end;

    if (tok.kind === 'Delimiter') {
      if (stmtStart !== null) {
        const end = Math.max(stmtEnd, stmtStart);
        out.push({
          start: stmtStart,
          end,
          text: input.slice(stmtStart, end),
          kind: classifyFirstWord(firstWord),
        });
        stmtStart = null;
        firstWord = null;
      }
      continue;
    }

    if (tok.kind === 'Whitespace' || tok.kind === 'Comment') {
      continue;
    }

    if (stmtStart === null) {
      stmtStart = tok.start;
    }
    stmtEnd = tok.end;
    if (firstWord === null) {
      firstWord = tok.text;
    }
  }

  if (stmtStart !== null) {
    const end = Math.max(stmtEnd, stmtStart);
    out.push({
      start: stmtStart,
      end,
      text: input.slice(stmtStart, end),
      kind: classifyFirstWord(firstWord),
    });
  }

  return out;
}

/**
 * Returns the statement containing `cursor` (or immediately preceding it before a delimiter).
 */
export function statementAt(input: string, cursor: number): ParsedStatement | null {
  const clamped = Math.max(0, Math.min(cursor, input.length));
  const stmts = splitSql(input);
  const direct = stmts.find((s) => s.start <= clamped && clamped <= s.end);
  if (direct) return direct;
  for (let i = stmts.length - 1; i >= 0; i--) {
    const s = stmts[i];
    if (s && s.end < clamped) return s;
  }
  return null;
}

/**
 * Returns all statements overlapping `[from, to]`.
 */
export function statementsInRange(input: string, from: number, to: number): ParsedStatement[] {
  const lo = Math.min(from, to);
  const hi = Math.max(from, to);
  if (lo === hi) {
    const single = statementAt(input, lo);
    return single ? [single] : [];
  }
  return splitSql(input).filter((s) => s.end >= lo && s.start <= hi);
}

function stripBackticks(s: string): string {
  const t = s.trim();
  if (t.startsWith('`') && t.endsWith('`') && t.length >= 2) {
    return t.slice(1, -1).replaceAll('``', '`');
  }
  return t.replace(/^`+/, '');
}

function lexNonTrivia(sql: string): Token[] {
  const out: Token[] = [];
  let pos = 0;
  while (pos < sql.length) {
    const tok = nextToken(sql, pos, ';');
    pos = tok.end;
    if (tok.kind !== 'Whitespace' && tok.kind !== 'Comment' && tok.kind !== 'VersionComment') {
      out.push(tok);
    }
  }
  return out;
}

function isIdentLike(tok: Token | undefined): boolean {
  return tok !== undefined && (tok.kind === 'Ident' || tok.kind === 'QuotedIdent');
}

function isKwEq(tok: Token | undefined, kw: string): boolean {
  return (
    tok !== undefined &&
    (tok.kind === 'Keyword' || tok.kind === 'Ident') &&
    tok.text.toUpperCase() === kw
  );
}

function isClauseBoundary(tok: Token | undefined): boolean {
  if (!tok) return true;
  if (
    tok.kind === 'Punctuation' &&
    (tok.text === ',' || tok.text === ';' || tok.text === '(' || tok.text === ')')
  ) {
    return true;
  }
  return KEYWORDS.has(tok.text.toUpperCase());
}

function extractTableRefs(tokens: Token[]): TableRef[] {
  const refs: TableRef[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (!tok) continue;
    if (isKwEq(tok, 'WITH')) {
      let j = i + 1;
      if (isKwEq(tokens[j], 'RECURSIVE')) j++;
      while (j < tokens.length) {
        const nameTok = tokens[j];
        if (nameTok && isIdentLike(nameTok) && isKwEq(tokens[j + 1], 'AS')) {
          refs.push({ schema: null, table: stripBackticks(nameTok.text), alias: null });
          j += 2;
          if (tokens[j]?.text === '(') {
            let d = 0;
            while (j < tokens.length) {
              const pt = tokens[j]?.text;
              if (pt === '(') d++;
              else if (pt === ')') {
                d = Math.max(0, d - 1);
                if (d === 0) {
                  j++;
                  break;
                }
              }
              j++;
            }
            if (tokens[j]?.text === ',') {
              j++;
              continue;
            }
          }
        }
        break;
      }
    }

    if (
      isKwEq(tok, 'FROM') ||
      isKwEq(tok, 'JOIN') ||
      isKwEq(tok, 'UPDATE') ||
      isKwEq(tok, 'INTO')
    ) {
      let j = i + 1;
      while (j < tokens.length) {
        const cur = tokens[j];
        if (!cur) break;
        if (cur.text === '(') {
          let d = 0;
          while (j < tokens.length) {
            const pt = tokens[j]?.text;
            if (pt === '(') d++;
            else if (pt === ')') {
              d = Math.max(0, d - 1);
              if (d === 0) {
                j++;
                break;
              }
            }
            j++;
          }
          if (isKwEq(tokens[j], 'AS')) j++;
          const aliasTok = tokens[j];
          if (aliasTok && isIdentLike(aliasTok) && !isClauseBoundary(aliasTok)) {
            const alias = stripBackticks(aliasTok.text);
            refs.push({ schema: null, table: alias, alias });
            j++;
          }
        } else if (isIdentLike(cur)) {
          const first = stripBackticks(cur.text);
          j++;
          let schema: string | null = null;
          let table = first;
          if (tokens[j]?.text === '.') {
            const nextTbl = tokens[j + 1];
            if (nextTbl && isIdentLike(nextTbl)) {
              schema = first;
              table = stripBackticks(nextTbl.text);
              j += 2;
            } else {
              j++;
              continue;
            }
          }
          if (isKwEq(tokens[j], 'AS')) j++;
          let alias: string | null = null;
          const aliasCand = tokens[j];
          if (aliasCand && isIdentLike(aliasCand) && !isClauseBoundary(aliasCand)) {
            alias = stripBackticks(aliasCand.text);
            j++;
          }
          refs.push({ schema, table, alias });
        } else {
          break;
        }
        if (tokens[j]?.text === ',') {
          j++;
          continue;
        }
        break;
      }
    }
  }
  return refs;
}

function extractPrefixAndDot(before: string): {
  prefix: string;
  replaceStart: number;
  dotQualifier: string | null;
} {
  let i = before.length;
  while (i > 0 && isWordChar(before.charAt(i - 1))) i--;
  let replaceStart = i;
  if (replaceStart > 0 && before.charAt(replaceStart - 1) === '`') replaceStart--;
  const prefix = stripBackticks(before.slice(replaceStart));

  let j = replaceStart;
  while (j > 0 && isWs(before.charAt(j - 1))) j--;
  if (j > 0 && before.charAt(j - 1) === '.') {
    let qEnd = j - 1;
    while (qEnd > 0 && isWs(before.charAt(qEnd - 1))) qEnd--;
    if (qEnd > 0 && before.charAt(qEnd - 1) === '`') {
      const qStart = before.lastIndexOf('`', qEnd - 2);
      if (qStart >= 0) {
        return {
          prefix,
          replaceStart,
          dotQualifier: stripBackticks(before.slice(qStart, qEnd)),
        };
      }
    } else {
      let qStart = qEnd;
      while (qStart > 0 && isWordChar(before.charAt(qStart - 1))) qStart--;
      if (qStart < qEnd) {
        return { prefix, replaceStart, dotQualifier: before.slice(qStart, qEnd) };
      }
    }
  }
  return { prefix, replaceStart, dotQualifier: null };
}

function lastSignificantClause(tokens: Token[]): string | null {
  for (let i = tokens.length - 1; i >= 0; i--) {
    const tok = tokens[i];
    if (tok && (tok.kind === 'Keyword' || tok.kind === 'Ident')) {
      const up = tok.text.toUpperCase();
      if (
        up === 'SELECT' ||
        up === 'FROM' ||
        up === 'JOIN' ||
        up === 'INTO' ||
        up === 'UPDATE' ||
        up === 'TABLE' ||
        up === 'TRUNCATE' ||
        up === 'DESCRIBE' ||
        up === 'DESC' ||
        up === 'USE' ||
        up === 'CALL' ||
        up === 'WHERE' ||
        up === 'ON' ||
        up === 'SET' ||
        up === 'BY' ||
        up === 'HAVING' ||
        up === 'AND' ||
        up === 'OR' ||
        up === 'WHEN' ||
        up === 'THEN' ||
        up === 'ELSE' ||
        up === 'CASE' ||
        up === 'DISTINCT' ||
        up === 'RETURNING' ||
        up === 'VALUES' ||
        up === 'LIMIT'
      ) {
        return up;
      }
    }
  }
  return null;
}

function detectInsertColumnList(tokens: Token[]): TableRef | null {
  let depth = 0;
  let openIdx = -1;
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    if (t?.text === '(') {
      depth++;
      openIdx = i;
    } else if (t?.text === ')') {
      depth--;
      if (depth <= 0) openIdx = -1;
    }
  }
  if (depth <= 0 || openIdx < 2) return null;
  const tblTok = tokens[openIdx - 1];
  if (!tblTok || !isIdentLike(tblTok)) return null;
  const table = stripBackticks(tblTok.text);

  const schemaTok = tokens[openIdx - 3];
  if (
    openIdx >= 4 &&
    tokens[openIdx - 2]?.text === '.' &&
    schemaTok &&
    isIdentLike(schemaTok) &&
    isKwEq(tokens[openIdx - 4], 'INTO')
  ) {
    return { schema: stripBackticks(schemaTok.text), table, alias: null };
  }
  if (isKwEq(tokens[openIdx - 2], 'INTO')) {
    return { schema: null, table, alias: null };
  }
  return null;
}

/**
 * Analyzes SQL context at `cursorOffset` for intelligent autocomplete (`P5-T09`).
 */
export function analyzeSqlContext(sql: string, cursorOffset: number): SqlContext {
  const cursor = Math.max(0, Math.min(cursorOffset, sql.length));
  const stmt = statementAt(sql, cursor);
  const stmtStart = stmt && cursor >= stmt.start ? stmt.start : cursor;
  const before = sql.slice(stmtStart, cursor);
  const tokensAll = lexNonTrivia(sql.slice(stmtStart));
  const tablesInScope = extractTableRefs(tokensAll);

  const { prefix, replaceStart: relStart, dotQualifier } = extractPrefixAndDot(before);
  const replaceStart = stmtStart + relStart;
  const replaceEnd = cursor;

  if (dotQualifier !== null) {
    const matched = tablesInScope.some(
      (t) =>
        (t.alias && t.alias.toLowerCase() === dotQualifier.toLowerCase()) ||
        t.table.toLowerCase() === dotQualifier.toLowerCase(),
    );
    if (matched) {
      return {
        scope: { type: 'Column', qualifier: dotQualifier, tablesInScope },
        prefix,
        replaceStart,
        replaceEnd,
      };
    }
    const prevClause = lastSignificantClause(lexNonTrivia(before));
    if (
      prevClause === 'FROM' ||
      prevClause === 'JOIN' ||
      prevClause === 'INTO' ||
      prevClause === 'UPDATE' ||
      prevClause === 'TABLE' ||
      prevClause === 'DESCRIBE' ||
      prevClause === 'DESC' ||
      prevClause === 'TRUNCATE'
    ) {
      return {
        scope: { type: 'Table', schemaPrefix: dotQualifier },
        prefix,
        replaceStart,
        replaceEnd,
      };
    }
    return {
      scope: { type: 'Column', qualifier: dotQualifier, tablesInScope },
      prefix,
      replaceStart,
      replaceEnd,
    };
  }

  const tokensBefore = lexNonTrivia(before.slice(0, relStart));
  const insertTbl = detectInsertColumnList(tokensBefore);
  if (insertTbl) {
    return {
      scope: { type: 'Column', qualifier: null, tablesInScope: [insertTbl] },
      prefix,
      replaceStart,
      replaceEnd,
    };
  }

  const clause = lastSignificantClause(tokensBefore);
  let scope: CompletionScope;
  switch (clause) {
    case 'USE':
      scope = { type: 'Schema' };
      break;
    case 'CALL':
      scope = { type: 'Routine' };
      break;
    case 'FROM':
    case 'JOIN':
    case 'INTO':
    case 'UPDATE':
    case 'TABLE':
    case 'TRUNCATE':
    case 'DESCRIBE':
    case 'DESC':
      scope = { type: 'Table', schemaPrefix: null };
      break;
    case 'SELECT':
    case 'WHERE':
    case 'ON':
    case 'SET':
    case 'BY':
    case 'HAVING':
    case 'AND':
    case 'OR':
    case 'WHEN':
    case 'THEN':
    case 'ELSE':
    case 'CASE':
    case 'DISTINCT':
    case 'RETURNING':
      scope = { type: 'Column', qualifier: null, tablesInScope };
      break;
    default:
      scope = { type: 'General', tablesInScope };
      break;
  }

  return { scope, prefix, replaceStart, replaceEnd };
}
