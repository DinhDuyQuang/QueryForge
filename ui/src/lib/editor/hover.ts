import { hoverTooltip, type Tooltip } from '@codemirror/view';
import { getLocale } from '../i18n/index.svelte';
import { MYSQL_FUNCTIONS } from './mysql-catalog';

export interface HoverMetaLookup {
  findColumnInfo: (word: string) => { table: string; columnType: string; nullable: boolean } | null;
}

/**
 * CodeMirror 6 hover tooltip for MySQL built-in functions and cached columns (`P10-T09`).
 */
export function createSqlHoverExtension(lookup?: HoverMetaLookup) {
  return hoverTooltip((view, pos): Tooltip | null => {
    const { from, to, text } = view.state.doc.lineAt(pos);
    let start = pos;
    let end = pos;
    while (start > from && /[A-Za-z0-9_$]/.test(text[start - from - 1] ?? '')) start--;
    while (end < to && /[A-Za-z0-9_$]/.test(text[end - from] ?? '')) end++;
    if (start === end) return null;

    const word = view.state.doc.sliceString(start, end);
    const upper = word.toUpperCase();
    const fn = MYSQL_FUNCTIONS.find((f) => f.name.toUpperCase() === upper);
    if (fn) {
      return {
        pos: start,
        end,
        above: true,
        create() {
          const dom = document.createElement('div');
          dom.className = 'qf-cm-hover';
          const sig = document.createElement('strong');
          sig.textContent = fn.signature;
          const desc = document.createElement('div');
          desc.textContent = getLocale() === 'vi' ? fn.vi : fn.en;
          dom.append(sig, desc);
          return { dom };
        },
      };
    }

    const col = lookup?.findColumnInfo(word);
    if (col) {
      return {
        pos: start,
        end,
        above: true,
        create() {
          const dom = document.createElement('div');
          dom.className = 'qf-cm-hover';
          const title = document.createElement('strong');
          title.textContent = `${col.table}.${word}`;
          const info = document.createElement('div');
          info.textContent = `${col.columnType} · ${col.nullable ? 'NULL' : 'NOT NULL'}`;
          dom.append(title, info);
          return { dom };
        },
      };
    }

    return null;
  });
}
