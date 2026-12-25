import { snippetCompletion, type Completion } from '@codemirror/autocomplete';

/**
 * CodeMirror 6 SQL snippets with Tab-navigable placeholders (`P10-T09`).
 */
export const SQL_SNIPPETS: readonly Completion[] = [
  snippetCompletion(
    'SELECT ${columns}\nFROM ${table}\nWHERE ${condition}\nORDER BY ${order_col}\nLIMIT ${100};',
    { label: 'sel', detail: 'SELECT ... FROM ... WHERE', type: 'keyword' },
  ),
  snippetCompletion(
    'SELECT ${cols}\nFROM ${t1} a\nINNER JOIN ${t2} b ON a.${id} = b.${fk}\nWHERE ${condition};',
    { label: 'seljoin', detail: 'SELECT with INNER JOIN', type: 'keyword' },
  ),
  snippetCompletion(
    'WITH ${cte_name} AS (\n  SELECT ${cols}\n  FROM ${table}\n  WHERE ${cond}\n)\nSELECT *\nFROM ${cte_name};',
    { label: 'cte', detail: 'WITH CTE query', type: 'keyword' },
  ),
  snippetCompletion(
    'SELECT *\nFROM ${outer_tbl} a\nWHERE EXISTS (\n  SELECT 1 FROM ${inner_tbl} b WHERE b.${fk} = a.${id}\n);',
    { label: 'exists', detail: 'EXISTS semi-join subquery', type: 'keyword' },
  ),
  snippetCompletion(
    'INSERT INTO ${table} (${col1}, ${col2})\nVALUES (${val1}, ${val2})\nAS new_row\nON DUPLICATE KEY UPDATE ${col2} = new_row.${col2};',
    { label: 'upsert', detail: 'INSERT ... ON DUPLICATE KEY UPDATE (8.0.19+)', type: 'keyword' },
  ),
  snippetCompletion(
    'INSERT INTO ${target_table} (${cols})\nSELECT ${cols}\nFROM ${source_table}\nWHERE ${cond};',
    { label: 'inssel', detail: 'INSERT INTO ... SELECT', type: 'keyword' },
  ),
  snippetCompletion(
    'UPDATE ${table} t\nINNER JOIN ${other} o ON t.${fk} = o.${id}\nSET t.${col} = ${val}\nWHERE ${cond};',
    { label: 'updjoin', detail: 'UPDATE with JOIN', type: 'keyword' },
  ),
  snippetCompletion('DELETE FROM ${table}\nWHERE ${cond}\nORDER BY ${id} ASC\nLIMIT ${1000};', {
    label: 'delbatch',
    detail: 'Chunked DELETE with LIMIT',
    type: 'keyword',
  }),
  snippetCompletion('START TRANSACTION;\n${/* statements */}\nCOMMIT;', {
    label: 'tx',
    detail: 'START TRANSACTION ... COMMIT',
    type: 'keyword',
  }),
];
