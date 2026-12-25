import { EditorSelection, type ChangeSpec, type StateCommand } from '@codemirror/state';

/**
 * Duplicates the line(s) containing each cursor or selection immediately below,
 * preserving column position on the duplicated line in a single undoable transaction (`P5-T06`).
 */
export const duplicateLinesOrSelection: StateCommand = (view) => {
  const { state } = view;
  const doc = state.doc;
  const changes: ChangeSpec[] = [];
  const nextRanges: ReturnType<typeof EditorSelection.range>[] = [];
  let cumulativeDelta = 0;

  // Merge overlapping line blocks for multiple cursors
  const blocks: {
    startLine: number;
    endLine: number;
    anchorCol: number;
    headCol: number;
    isForward: boolean;
    empty: boolean;
  }[] = [];

  for (const range of state.selection.ranges) {
    const fromLine = doc.lineAt(range.from);
    let toLine = doc.lineAt(range.to);
    // If selection ends at column 0 of a subsequent line, don't include that trailing line
    if (!range.empty && range.to === toLine.from && toLine.number > fromLine.number) {
      toLine = doc.line(toLine.number - 1);
    }

    const last = blocks[blocks.length - 1];
    if (last && fromLine.number <= last.endLine) {
      last.endLine = Math.max(last.endLine, toLine.number);
    } else {
      const anchorLine = doc.lineAt(range.anchor);
      const headLine = doc.lineAt(range.head);
      blocks.push({
        startLine: fromLine.number,
        endLine: toLine.number,
        anchorCol: range.anchor - anchorLine.from,
        headCol: range.head - headLine.from,
        isForward: range.head >= range.anchor,
        empty: range.empty,
      });
    }
  }

  for (const blk of blocks) {
    const first = doc.line(blk.startLine);
    const last = doc.line(blk.endLine);
    const blockText = doc.sliceString(first.from, last.to);
    const lineBreak = state.lineBreak;
    const insertText = lineBreak + blockText;
    const insertPos = last.to;

    changes.push({ from: insertPos, to: insertPos, insert: insertText });

    const newBlockStart = insertPos + lineBreak.length + cumulativeDelta;
    if (blk.empty) {
      const targetOffset = Math.min(blk.headCol, blockText.length);
      const pos = newBlockStart + targetOffset;
      nextRanges.push(EditorSelection.cursor(pos));
    } else {
      const newBlockEnd = newBlockStart + blockText.length;
      if (blk.isForward) {
        nextRanges.push(EditorSelection.range(newBlockStart, newBlockEnd));
      } else {
        nextRanges.push(EditorSelection.range(newBlockEnd, newBlockStart));
      }
    }
    cumulativeDelta += insertText.length;
  }

  view.dispatch(
    state.update({
      changes,
      selection: EditorSelection.create(nextRanges, state.selection.mainIndex),
      scrollIntoView: true,
      userEvent: 'input.duplicate',
    }),
  );
  return true;
};

/**
 * Toggles `-- ` line comments across all lines touched by each selection (`P5-T06`).
 */
export const toggleSqlComment: StateCommand = (view) => {
  const { state } = view;
  const doc = state.doc;
  const lineNumbers = new Set<number>();

  for (const range of state.selection.ranges) {
    const startLine = doc.lineAt(range.from).number;
    let endLine = doc.lineAt(range.to).number;
    if (!range.empty && range.to === doc.line(endLine).from && endLine > startLine) {
      endLine -= 1;
    }
    for (let ln = startLine; ln <= endLine; ln++) {
      lineNumbers.add(ln);
    }
  }

  const sorted = Array.from(lineNumbers).sort((a, b) => a - b);
  const allCommented = sorted.every((ln) => /^\s*--(\s|$)/.test(doc.line(ln).text));
  const changes: ChangeSpec[] = [];

  for (const ln of sorted) {
    const line = doc.line(ln);
    if (allCommented) {
      const match = /^(\s*)--\s?/.exec(line.text);
      if (match) {
        const wsLen = (match[1] ?? '').length;
        changes.push({
          from: line.from + wsLen,
          to: line.from + match[0].length,
          insert: '',
        });
      }
    } else {
      changes.push({ from: line.from, to: line.from, insert: '-- ' });
    }
  }

  if (changes.length === 0) return false;
  view.dispatch(state.update({ changes, userEvent: 'input.comment' }));
  return true;
};
