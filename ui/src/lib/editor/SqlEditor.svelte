<script lang="ts">
  import {
    autocompletion,
    closeBrackets,
    closeBracketsKeymap,
    completionKeymap,
  } from '@codemirror/autocomplete';
  import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
  import { MySQL, sql as sqlLang } from '@codemirror/lang-sql';
  import { bracketMatching, foldGutter, foldKeymap, indentOnInput } from '@codemirror/language';
  import { lintGutter, setDiagnostics, type Diagnostic } from '@codemirror/lint';
  import { search, searchKeymap, selectNextOccurrence } from '@codemirror/search';
  import {
    Compartment,
    EditorSelection,
    EditorState,
    StateEffect,
    StateField,
  } from '@codemirror/state';
  import {
    Decoration,
    type DecorationSet,
    EditorView,
    highlightActiveLine,
    highlightActiveLineGutter,
    keymap,
    lineNumbers,
    tooltips,
    type ViewUpdate,
  } from '@codemirror/view';
  import { onDestroy, onMount } from 'svelte';
  import { setActiveContext } from '../commands/registry.svelte';
  import { getAppSettings } from '../settings/store.svelte';
  import { createSqlAutocompleteExtension, lookupCachedColumn } from './autocomplete';
  import { duplicateLinesOrSelection, toggleSqlComment } from './commands';
  import { createSqlHoverExtension } from './hover';
  import { statementAt } from './sql-parser';
  import { qfEditorTheme, qfHighlightStyle } from './theme';

  export interface EditorErrorDiagnostic {
    line: number | null;
    message: string;
  }

  interface Props {
    value: string;
    cursorOffset?: number;
    scrollTop?: number;
    sessionId?: string;
    currentSchema?: string | null;
    errorDiagnostic?: EditorErrorDiagnostic | null;
    onchange?: (value: string, cursorOffset: number, selectionText: string) => void;
    oncursorchange?: (cursorOffset: number, selectionText: string) => void;
    onscrollchange?: (scrollTop: number) => void;
  }

  let {
    value,
    cursorOffset = 0,
    scrollTop = 0,
    sessionId = '',
    currentSchema = null,
    errorDiagnostic = null,
    onchange,
    oncursorchange,
    onscrollchange,
  }: Props = $props();

  let hostEl: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined = $state();
  let applyingExternal = false;

  const settings = $derived(getAppSettings());

  const fontComp = new Compartment();
  const tabSizeComp = new Compartment();
  const wrapComp = new Compartment();
  const lineNumComp = new Compartment();
  const completionComp = new Compartment();

  const setActiveStmtEffect = StateEffect.define<{ from: number; to: number } | null>();
  const activeStmtMark = Decoration.mark({ class: 'cm-qf-active-stmt' });
  const activeStmtField = StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update(decos, tr) {
      for (const eff of tr.effects) {
        if (eff.is(setActiveStmtEffect)) {
          if (!eff.value || eff.value.from >= eff.value.to) return Decoration.none;
          return Decoration.set([activeStmtMark.range(eff.value.from, eff.value.to)]);
        }
      }
      return decos.map(tr.changes);
    },
    provide: (f) => EditorView.decorations.from(f),
  });

  function buildFontTheme() {
    const ed = settings.editor;
    return EditorView.theme({
      '&': {
        fontFamily: ed.font_family,
        fontSize: `${ed.font_size}px`,
        fontVariantLigatures: ed.ligatures ? 'normal' : 'none',
      },
      '.cm-content, .cm-gutters': {
        fontFamily: ed.font_family,
        fontSize: `${ed.font_size}px`,
      },
    });
  }

  function updateActiveStatementHighlight(edView: EditorView): void {
    const docText = edView.state.doc.toString();
    const head = edView.state.selection.main.head;
    const stmt = statementAt(docText, head);
    edView.dispatch({
      effects: setActiveStmtEffect.of(stmt ? { from: stmt.start, to: stmt.end } : null),
    });
  }

  export function getSelectionText(): string {
    if (!view) return '';
    const sel = view.state.selection.main;
    if (sel.empty) return '';
    return view.state.sliceDoc(sel.from, sel.to);
  }

  export function getCurrentStatementText(): string {
    if (!view) return '';
    const docText = view.state.doc.toString();
    const head = view.state.selection.main.head;
    return statementAt(docText, head)?.text ?? docText;
  }

  export function replaceDocumentOrSelection(newText: string, replaceSelectionOnly: boolean): void {
    if (!view) return;
    const sel = view.state.selection.main;
    if (replaceSelectionOnly && !sel.empty) {
      view.dispatch({
        changes: { from: sel.from, to: sel.to, insert: newText },
        selection: EditorSelection.range(sel.from, sel.from + newText.length),
      });
    } else {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: newText },
      });
    }
  }

  export function insertTextAtCursor(snippetText: string): void {
    if (!view) return;
    const head = view.state.selection.main.head;
    view.dispatch({
      changes: { from: head, to: head, insert: snippetText },
      selection: EditorSelection.cursor(head + snippetText.length),
    });
    view.focus();
  }

  export function focus(): void {
    view?.focus();
  }

  onMount(() => {
    if (!hostEl) return;

    const acExt = createSqlAutocompleteExtension({
      getSessionId: () => sessionId,
      getSchema: () => currentSchema,
      getEnabled: () => settings.editor.autocomplete,
      getUppercaseKeywords: () => settings.editor.uppercase_keywords,
    });

    const clampedOffset = Math.max(0, Math.min(cursorOffset, value.length));
    const startState = EditorState.create({
      doc: value,
      selection: EditorSelection.cursor(clampedOffset),
      extensions: [
        lineNumComp.of(settings.editor.line_numbers ? lineNumbers() : []),
        highlightActiveLineGutter(),
        history(),
        foldGutter(),
        indentOnInput(),
        bracketMatching(),
        closeBrackets(),
        search({ top: true }),
        highlightActiveLine(),
        EditorState.allowMultipleSelections.of(true),
        tabSizeComp.of(EditorState.tabSize.of(settings.editor.tab_size)),
        wrapComp.of(settings.editor.word_wrap ? EditorView.lineWrapping : []),
        fontComp.of(buildFontTheme()),
        sqlLang({ dialect: MySQL }),
        qfEditorTheme,
        qfHighlightStyle,
        activeStmtField,
        lintGutter(),
        tooltips({ position: 'fixed' }),
        completionComp.of(acExt),
        createSqlHoverExtension({
          findColumnInfo: (word) => lookupCachedColumn(sessionId, currentSchema, word),
        }),
        keymap.of([
          { key: 'Mod-Enter', run: () => true, preventDefault: true },
          { key: 'Mod-d', run: duplicateLinesOrSelection, preventDefault: true },
          { key: 'Mod-Alt-d', run: selectNextOccurrence, preventDefault: true },
          { key: 'Mod-/', run: toggleSqlComment, preventDefault: true },
          ...closeBracketsKeymap,
          ...defaultKeymap,
          ...searchKeymap,
          ...historyKeymap,
          ...foldKeymap,
          ...completionKeymap,
          indentWithTab,
        ]),
        EditorView.domEventHandlers({
          focus: () => {
            setActiveContext('editor');
          },
          blur: () => {
            queueMicrotask(() => setActiveContext('global'));
          },
          scroll: (_ev, edView) => {
            onscrollchange?.(edView.scrollDOM.scrollTop);
          },
        }),
        EditorView.updateListener.of((update: ViewUpdate) => {
          if (applyingExternal) return;
          const head = update.state.selection.main.head;
          const sel = update.state.selection.main;
          const selText = sel.empty ? '' : update.state.sliceDoc(sel.from, sel.to);
          if (update.docChanged) {
            onchange?.(update.state.doc.toString(), head, selText);
            updateActiveStatementHighlight(update.view);
          } else if (update.selectionSet) {
            oncursorchange?.(head, selText);
            updateActiveStatementHighlight(update.view);
          }
        }),
      ],
    });

    const edView = new EditorView({ state: startState, parent: hostEl });
    view = edView;
    updateActiveStatementHighlight(edView);
    if (scrollTop > 0) {
      requestAnimationFrame(() => {
        if (view) view.scrollDOM.scrollTop = scrollTop;
      });
    }
  });

  // Sync external value changes (tab switch / reload / format)
  $effect(() => {
    const edView = view;
    if (!edView) return;
    const current = edView.state.doc.toString();
    if (value !== current) {
      applyingExternal = true;
      const clamped = Math.max(0, Math.min(cursorOffset, value.length));
      edView.dispatch({
        changes: { from: 0, to: current.length, insert: value },
        selection: EditorSelection.cursor(clamped),
      });
      applyingExternal = false;
      updateActiveStatementHighlight(edView);
      if (scrollTop >= 0) {
        requestAnimationFrame(() => {
          if (view) view.scrollDOM.scrollTop = scrollTop;
        });
      }
    }
  });

  // Runtime compartment reconfiguration on settings change
  $effect(() => {
    const edView = view;
    if (!edView) return;
    const ed = settings.editor;
    edView.dispatch({
      effects: [
        fontComp.reconfigure(buildFontTheme()),
        tabSizeComp.reconfigure(EditorState.tabSize.of(ed.tab_size)),
        wrapComp.reconfigure(ed.word_wrap ? EditorView.lineWrapping : []),
        lineNumComp.reconfigure(ed.line_numbers ? lineNumbers() : []),
        completionComp.reconfigure(
          ed.autocomplete
            ? createSqlAutocompleteExtension({
                getSessionId: () => sessionId,
                getSchema: () => currentSchema,
                getEnabled: () => ed.autocomplete,
                getUppercaseKeywords: () => ed.uppercase_keywords,
              })
            : autocompletion({ override: [] }),
        ),
      ],
    });
  });

  // Server error diagnostic gutter + underline
  $effect(() => {
    const edView = view;
    if (!edView) return;
    if (!errorDiagnostic) {
      edView.dispatch(setDiagnostics(edView.state, []));
      return;
    }
    const lineNum = Math.max(1, Math.min(errorDiagnostic.line ?? 1, edView.state.doc.lines));
    const line = edView.state.doc.line(lineNum);
    const diag: Diagnostic = {
      from: line.from,
      to: Math.max(line.from, line.to),
      severity: 'error',
      message: errorDiagnostic.message,
    };
    edView.dispatch(setDiagnostics(edView.state, [diag]));
  });

  onDestroy(() => {
    setActiveContext('global');
    view?.destroy();
    view = undefined;
  });
</script>

<div class="qf-sql-editor" bind:this={hostEl}></div>

<style>
  .qf-sql-editor {
    flex: 1;
    min-height: 0;
    width: 100%;
    overflow: hidden;
  }
</style>
