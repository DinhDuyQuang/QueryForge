<script lang="ts">
  import { Button, Input, pushToast } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { getLocale, t } from '../i18n/index.svelte';
  import { searchGuideTopics } from './search';

  interface Props {
    onOpenInEditor: (sql: string, title?: string) => void;
  }

  let { onOpenInEditor }: Props = $props();

  let searchQuery = $state('');
  let selectedId = $state<string>('select-overview');

  const locale = $derived(getLocale());
  const lang = $derived<'en' | 'vi'>(locale === 'vi' ? 'vi' : 'en');
  const topics = $derived(searchGuideTopics(searchQuery, lang));
  const activeTopic = $derived(topics.find((item) => item.id === selectedId) ?? topics[0] ?? null);

  const EXECUTION_STEPS: readonly {
    step: number;
    clause: string;
    en: string;
    vi: string;
  }[] = [
    {
      step: 1,
      clause: 'FROM',
      en: 'Identify source tables / subqueries.',
      vi: 'Xác định bảng nguồn / bảng tạm.',
    },
    {
      step: 2,
      clause: 'JOIN',
      en: 'Combine rows using ON conditions.',
      vi: 'Ghép nối các bảng theo điều kiện ON.',
    },
    {
      step: 3,
      clause: 'WHERE',
      en: 'Filter individual rows before grouping.',
      vi: 'Lọc từng dòng dữ liệu trước khi gom nhóm.',
    },
    {
      step: 4,
      clause: 'GROUP BY',
      en: 'Group rows sharing column values.',
      vi: 'Gom nhóm các dòng có cùng giá trị.',
    },
    {
      step: 5,
      clause: 'HAVING',
      en: 'Filter aggregated groups.',
      vi: 'Lọc lại các nhóm sau khi đã tính tổng hợp.',
    },
    {
      step: 6,
      clause: 'SELECT',
      en: 'Compute expressions, aliases, and window functions.',
      vi: 'Chọn cột, tính biểu thức, alias và window function.',
    },
    {
      step: 7,
      clause: 'DISTINCT',
      en: 'Remove duplicate rows from output.',
      vi: 'Loại bỏ các dòng trùng lặp.',
    },
    {
      step: 8,
      clause: 'ORDER BY',
      en: 'Sort the resulting rows (ASC / DESC).',
      vi: 'Sắp xếp kết quả trả về (ASC / DESC).',
    },
    {
      step: 9,
      clause: 'LIMIT',
      en: 'Slice the final page of rows.',
      vi: 'Giới hạn số dòng trả về (phân trang).',
    },
  ];

  const STANDARD_STRUCTURE = `SELECT [DISTINCT] col1, COUNT(*) AS total
FROM table_a AS a
INNER JOIN table_b AS b ON b.a_id = a.id
WHERE a.status = 'active'
GROUP BY col1
HAVING COUNT(*) > 1
ORDER BY total DESC
LIMIT 50 OFFSET 0;`;

  async function copySql(sql: string): Promise<void> {
    try {
      await navigator.clipboard?.writeText(sql);
      pushToast(t('guide.copied'), 'info');
    } catch {
      // ignore clipboard errors outside focus
    }
  }
</script>

<div class="qf-guide-workspace">
  <aside class="qf-guide-nav">
    <div class="qf-guide-nav-head">
      <Icon name="code" size={16} />
      <h2>{t('guide.title')}</h2>
    </div>
    <div class="qf-guide-nav-search">
      <Input bind:value={searchQuery} placeholder={t('guide.searchPlaceholder')} />
    </div>
    <div class="qf-guide-nav-list">
      {#each topics as topic (topic.id)}
        <button
          type="button"
          class="qf-guide-nav-item {activeTopic?.id === topic.id ? 'is-active' : ''}"
          onclick={() => (selectedId = topic.id)}
        >
          <span class="qf-guide-nav-title">{topic.title[lang]}</span>
          {#if topic.minVersion}
            <span class="qf-guide-ver">MySQL {topic.minVersion}+</span>
          {/if}
        </button>
      {/each}
    </div>
  </aside>

  <main class="qf-guide-main">
    <!-- Execution Order & Standard Structure Overview -->
    <section class="qf-guide-overview-card">
      <div class="qf-guide-overview-col">
        <h3>{t('guide.executionOrderTitle')}</h3>
        <ol class="qf-exec-order-list">
          {#each EXECUTION_STEPS as item (item.step)}
            <li>
              <span class="qf-exec-step-num">{item.step}</span>
              <code class="qf-exec-clause">{item.clause}</code>
              <span class="qf-exec-desc">{lang === 'vi' ? item.vi : item.en}</span>
            </li>
          {/each}
        </ol>
      </div>
      <div class="qf-guide-overview-col">
        <div class="qf-guide-struct-head">
          <h3>{t('guide.structureTitle')}</h3>
          <div class="qf-guide-actions">
            <Button variant="ghost" size="sm" onclick={() => void copySql(STANDARD_STRUCTURE)}>
              {t('guide.copySql')}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onclick={() => onOpenInEditor(STANDARD_STRUCTURE, 'SQL Template.sql')}
            >
              {t('guide.openInEditor')}
            </Button>
          </div>
        </div>
        <pre class="qf-guide-code-block">{STANDARD_STRUCTURE}</pre>
      </div>
    </section>

    {#if activeTopic}
      <section class="qf-guide-detail-card">
        <div class="qf-guide-detail-head">
          <div>
            <h3>{activeTopic.title[lang]}</h3>
            <p class="qf-guide-summary">{activeTopic.summary[lang]}</p>
          </div>
          {#if activeTopic.minVersion}
            <span class="qf-guide-badge">MySQL {activeTopic.minVersion}+</span>
          {/if}
        </div>

        <div class="qf-guide-section">
          <h4>{t('guide.syntax')}</h4>
          <pre class="qf-guide-code-block">{activeTopic.syntax}</pre>
        </div>

        <div class="qf-guide-section">
          <h4>{t('guide.examples')}</h4>
          {#each activeTopic.examples as ex (ex.label)}
            <div class="qf-guide-example">
              <div class="qf-guide-example-head">
                <strong>{ex.label}</strong>
                <div class="qf-guide-actions">
                  <Button variant="ghost" size="sm" onclick={() => void copySql(ex.sql)}>
                    {t('guide.copySql')}
                  </Button>
                  <Button
                    variant="primary"
                    size="sm"
                    onclick={() => onOpenInEditor(ex.sql, `${ex.label}.sql`)}
                  >
                    {t('guide.openInEditor')}
                  </Button>
                </div>
              </div>
              <pre class="qf-guide-code-block">{ex.sql}</pre>
            </div>
          {/each}
        </div>

        <div class="qf-guide-notes-grid">
          <div class="qf-guide-note">
            <h4>{t('guide.pitfalls')}</h4>
            <p>{activeTopic.pitfalls[lang]}</p>
          </div>
          <div class="qf-guide-note">
            <h4>{t('guide.performance')}</h4>
            <p>{activeTopic.performance[lang]}</p>
          </div>
        </div>

        <small class="qf-guide-ref">{activeTopic.docsRef}</small>
      </section>
    {/if}
  </main>
</div>

<style>
  .qf-guide-workspace {
    display: flex;
    width: 100%;
    height: 100%;
    min-height: 0;
    background: var(--bg-app);
    color: var(--fg-default);
  }
  .qf-guide-nav {
    width: 280px;
    min-width: 220px;
    border-right: var(--qf-border-width) solid var(--border);
    background: var(--bg-panel);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .qf-guide-nav-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px 8px;
    border-bottom: var(--qf-border-width) solid var(--border);
  }
  .qf-guide-nav-head h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .qf-guide-nav-search {
    padding: 8px 10px;
  }
  .qf-guide-nav-list {
    flex: 1;
    overflow-y: auto;
    padding: 4px 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .qf-guide-nav-item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 8px 10px;
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid transparent;
    background: transparent;
    color: var(--fg-default);
    text-align: left;
    cursor: pointer;
  }
  .qf-guide-nav-item:hover {
    background: var(--bg-hover);
  }
  .qf-guide-nav-item.is-active {
    background: var(--bg-active);
    border-color: var(--accent);
  }
  .qf-guide-nav-title {
    font-size: 12px;
    font-weight: 500;
  }
  .qf-guide-ver,
  .qf-guide-badge {
    font-size: 10px;
    color: var(--fg-muted);
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--qf-radius-sm);
    padding: 1px 6px;
  }
  .qf-guide-main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .qf-guide-overview-card,
  .qf-guide-detail-card {
    background: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-panel);
    padding: 16px;
  }
  .qf-guide-overview-card {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 16px;
  }
  .qf-guide-overview-col h3,
  .qf-guide-detail-head h3 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--fg-default);
  }
  .qf-exec-order-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .qf-exec-order-list li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .qf-exec-step-num {
    width: 20px;
    height: 20px;
    border-radius: var(--qf-radius-full);
    background: var(--accent);
    color: var(--fg-on-accent);
    font-size: 11px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .qf-exec-clause {
    min-width: 78px;
    font-family: var(--editor-font-family);
    font-weight: 600;
    color: var(--syntax-keyword);
  }
  .qf-exec-desc {
    color: var(--fg-muted);
  }
  .qf-guide-struct-head,
  .qf-guide-detail-head,
  .qf-guide-example-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
  }
  .qf-guide-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .qf-guide-code-block {
    margin: 0;
    padding: 10px 12px;
    background: var(--bg-app);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-family: var(--editor-font-family);
    font-size: 12px;
    line-height: 1.5;
    color: var(--fg-default);
    overflow-x: auto;
    user-select: text;
  }
  .qf-guide-summary {
    margin: 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .qf-guide-section {
    margin-top: 14px;
  }
  .qf-guide-section h4,
  .qf-guide-note h4 {
    margin: 0 0 6px;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--fg-muted);
  }
  .qf-guide-example {
    margin-bottom: 10px;
  }
  .qf-guide-notes-grid {
    margin-top: 14px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 12px;
  }
  .qf-guide-note {
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    padding: 10px 12px;
  }
  .qf-guide-note p {
    margin: 0;
    font-size: 12px;
    color: var(--fg-default);
  }
  .qf-guide-ref {
    display: block;
    margin-top: 12px;
    color: var(--fg-muted);
    font-size: 11px;
  }
</style>
