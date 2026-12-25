import { analyzeSqlContext } from '../editor/sql-parser';
import { GUIDE_TOPICS, type GuideTopic } from './topics';

export function searchGuideTopics(query: string, lang: 'en' | 'vi'): GuideTopic[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...GUIDE_TOPICS];
  const terms = q.split(/\s+/).filter(Boolean);
  return GUIDE_TOPICS.map((topic) => {
    const haystack = [
      topic.title[lang],
      topic.summary[lang],
      topic.syntax,
      topic.pitfalls[lang],
      ...topic.keywords,
      ...topic.statementKinds,
    ]
      .join(' ')
      .toLowerCase();
    let score = 0;
    for (const term of terms) {
      if (topic.title[lang].toLowerCase().includes(term)) score += 5;
      if (topic.keywords.some((k) => k.includes(term))) score += 3;
      if (haystack.includes(term)) score += 1;
    }
    return { topic, score };
  })
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.topic);
}

/**
 * Matches the best SQL Guide topic for the statement and clause around `cursorOffset` (`P10-T08`).
 */
export function matchGuideTopicForSql(sql: string, cursorOffset: number): GuideTopic | null {
  const ctx = analyzeSqlContext(sql, cursorOffset);
  const before = sql.slice(0, cursorOffset).toUpperCase();
  const stmtUpper = before.slice(Math.max(0, before.lastIndexOf(';'))).trim();

  if (/^\s*WITH\b/.test(stmtUpper) || /\b(OVER|JOIN)\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'joins-window-cte') ?? null;
  }
  if (/\b(EXISTS|LATERAL)\b/.test(stmtUpper) || /\(\s*SELECT\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'nested-queries') ?? null;
  }
  if (/^\s*INSERT\b|^\s*REPLACE\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'insert-variants') ?? null;
  }
  if (/^\s*UPDATE\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'update-variants') ?? null;
  }
  if (/^\s*(DELETE|TRUNCATE)\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'delete-variants') ?? null;
  }
  if (
    /^\s*(START\s+TRANSACTION|BEGIN|COMMIT|ROLLBACK|CREATE\s+INDEX|ALTER\s+TABLE)\b/.test(stmtUpper)
  ) {
    return GUIDE_TOPICS.find((t) => t.id === 'transactions-indexes-types') ?? null;
  }
  if (ctx.scope.type !== 'General' || /^\s*SELECT\b/.test(stmtUpper)) {
    return GUIDE_TOPICS.find((t) => t.id === 'select-overview') ?? null;
  }
  return GUIDE_TOPICS[0] ?? null;
}
