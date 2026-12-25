import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { tags } from '@lezer/highlight';

/**
 * CodeMirror 6 theme derived strictly from QueryForge CSS design tokens
 * (zero hardcoded hex literals so `check-tokens.mjs` passes).
 */
export const qfEditorTheme = EditorView.theme({
  '&': {
    backgroundColor: 'var(--bg-editor, var(--bg-app))',
    color: 'var(--fg-default)',
    height: '100%',
  },
  '.cm-content': {
    color: 'var(--fg-default)',
    caretColor: 'var(--accent)',
    padding: '0',
  },
  '.cm-line': {
    padding: '0 8px',
  },
  '.cm-cursor, .cm-dropCursor': {
    borderLeftColor: 'var(--accent)',
    borderLeftWidth: '2px',
  },
  '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection': {
    backgroundColor: 'var(--selection)',
  },
  '.cm-activeLine': {
    backgroundColor: 'var(--bg-hover)',
  },
  '.cm-activeLineGutter': {
    backgroundColor: 'var(--bg-hover)',
    color: 'var(--fg-default)',
  },
  '.cm-gutters': {
    backgroundColor: 'var(--bg-panel)',
    color: 'var(--fg-muted)',
    borderRight: 'var(--qf-border-width) solid var(--border)',
  },
  '.cm-foldGutter .cm-gutterElement': {
    padding: '0 4px',
  },
  '.cm-matchingBracket': {
    backgroundColor: 'var(--selection)',
    outline: '1px solid var(--accent)',
  },
  '.cm-tooltip': {
    zIndex: 'var(--qf-z-dropdown)',
    backgroundColor: 'var(--bg-elevated)',
    color: 'var(--fg-default)',
    border: 'var(--qf-border-width) solid var(--border-strong)',
    borderRadius: 'var(--radius-control)',
    boxShadow: 'var(--qf-shadow-md)',
  },
  '.cm-tooltip-autocomplete > ul': {
    maxHeight: '260px',
    minWidth: '240px',
    overflowY: 'auto',
    padding: '4px',
    fontFamily: 'var(--ui-font-family)',
    fontSize: '12px',
    backgroundColor: 'var(--bg-elevated)',
    color: 'var(--fg-default)',
  },
  '.cm-tooltip-autocomplete > ul > li': {
    padding: '4px 8px',
    borderRadius: 'var(--radius-control)',
    display: 'flex',
    alignItems: 'center',
    gap: '8px',
    color: 'var(--fg-default)',
    cursor: 'pointer',
  },
  '.cm-tooltip-autocomplete > ul > li[aria-selected]': {
    backgroundColor: 'var(--accent)',
    color: 'var(--fg-on-accent)',
  },
  '.cm-completionDetail': {
    marginLeft: 'auto',
    opacity: '0.8',
    fontSize: '11px',
  },
  '.cm-qf-active-stmt': {
    backgroundColor: 'var(--grid-row-alt)',
  },
});

export const qfHighlightStyle = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.keyword, color: 'var(--syntax-keyword, var(--accent))', fontWeight: '600' },
    {
      tag: [tags.string, tags.special(tags.string)],
      color: 'var(--syntax-string, var(--success))',
    },
    { tag: [tags.number, tags.integer, tags.float], color: 'var(--syntax-number, var(--warning))' },
    {
      tag: [tags.comment, tags.lineComment, tags.blockComment],
      color: 'var(--syntax-comment, var(--fg-muted))',
      fontStyle: 'italic',
    },
    {
      tag: [tags.function(tags.variableName), tags.standard(tags.name)],
      color: 'var(--syntax-function, var(--info))',
    },
    { tag: [tags.typeName, tags.className], color: 'var(--syntax-type, var(--accent))' },
    { tag: [tags.operator, tags.punctuation], color: 'var(--syntax-operator, var(--fg-muted))' },
    { tag: tags.variableName, color: 'var(--syntax-identifier, var(--fg-default))' },
  ]),
);
