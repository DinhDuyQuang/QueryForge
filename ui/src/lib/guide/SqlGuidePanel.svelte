<script lang="ts">
  import { Button, IconButton, Input } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { getLocale, t } from '../i18n/index.svelte';
  import { matchGuideTopicForSql, searchGuideTopics } from './search';
  import type { GuideTopic } from './topics';

  interface Props {
    sql: string;
    cursorOffset: number;
    onInsertSql: (snippetSql: string) => void;
    onRunSample?: (selectSql: string) => void;
    onClose: () => void;
  }

  let { sql, cursorOffset, onInsertSql, onRunSample, onClose }: Props = $props();

  let searchQuery = $state('');
  let pinnedId = $state<string | null>(null);
  let manualId = $state<string | null>(null);

  const locale = $derived(getLocale());
  const lang = $derived<'en' | 'vi'>(locale === 'vi' ? 'vi' : 'en');
  const results = $derived(searchGuideTopics(searchQuery, lang));
  const contextTopic = $derived(matchGuideTopicForSql(sql, cursorOffset));

  const activeTopic = $derived.by((): GuideTopic | null => {
    const id = pinnedId ?? manualId;
    if (id) {
      const found =
        results.find((x) => x.id === id) ?? searchGuideTopics('', lang).find((x) => x.id === id);
      if (found) return found;
    }
    return searchQuery.trim() ? (results[0] ?? null) : (contextTopic ?? results[0] ?? null);
  });
</script>

<aside class="qf-guide-panel" aria-label={t('guide.title')}>
  <header class="qf-guide-head">
    <div class="qf-guide-title">
      <Icon name="info" size={15} />
      <span>{t('guide.title')}</span>
    </div>
    <IconButton icon="close" label={t('common.close')} size={14} onclick={onClose} />
  </header>

  <div class="qf-guide-search">
    <Input bind:value={searchQuery} placeholder={t('guide.searchPlaceholder')} />
  </div>

  <div class="qf-guide-topic-pills">
    {#each results as topic (topic.id)}
      <button
        type="button"
        class={`qf-guide-pill ${activeTopic?.id === topic.id ? 'is-active' : ''}`}
        onclick={() => {
          manualId = topic.id;
        }}
      >
        {topic.title[lang]}
      </button>
    {/each}
  </div>

  {#if activeTopic}
    <div class="qf-guide-content">
      <div class="qf-guide-topic-head">
        <h4>{activeTopic.title[lang]}</h4>
        <Button
          variant="ghost"
          size="sm"
          onclick={() => (pinnedId = pinnedId === activeTopic.id ? null : activeTopic.id)}
        >
          {pinnedId === activeTopic.id ? t('guide.unpin') : t('guide.pin')}
        </Button>
      </div>

      <p class="qf-guide-summary">{activeTopic.summary[lang]}</p>

      <div class="qf-guide-sec">
        <h5>{t('guide.syntax')}</h5>
        <pre class="qf-guide-code">{activeTopic.syntax}</pre>
      </div>

      <div class="qf-guide-sec">
        <h5>{t('guide.examples')}</h5>
        {#each activeTopic.examples as ex (ex.label)}
          <div class="qf-guide-ex">
            <div class="qf-guide-ex-head">
              <span>{ex.label}</span>
              <div class="qf-guide-ex-actions">
                <Button variant="ghost" size="sm" onclick={() => onInsertSql(ex.sql)}>
                  {t('guide.insert')}
                </Button>
                {#if ex.runnableSelect && onRunSample}
                  <Button variant="secondary" size="sm" onclick={() => onRunSample?.(ex.sql)}>
                    {t('guide.runSample')}
                  </Button>
                {/if}
              </div>
            </div>
            <pre class="qf-guide-code">{ex.sql}</pre>
          </div>
        {/each}
      </div>

      <div class="qf-guide-sec">
        <h5>{t('guide.pitfalls')}</h5>
        <p>{activeTopic.pitfalls[lang]}</p>
      </div>

      <div class="qf-guide-sec">
        <h5>{t('guide.performance')}</h5>
        <p>{activeTopic.performance[lang]}</p>
      </div>

      <small class="qf-guide-ref">{activeTopic.docsRef}</small>
    </div>
  {/if}
</aside>

<style>
  .qf-guide-panel {
    width: 340px;
    min-width: 280px;
    border-left: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .qf-guide-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .qf-guide-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    font-size: var(--text-sm);
  }
  .qf-guide-search {
    padding: 8px 10px 4px;
  }
  .qf-guide-topic-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 4px 10px 8px;
    border-bottom: 1px solid var(--border-subtle);
    max-height: 92px;
    overflow: auto;
  }
  .qf-guide-pill {
    border: 1px solid var(--border-subtle);
    background: var(--bg-base);
    color: var(--text-secondary);
    font-size: 11px;
    padding: 2px 7px;
    border-radius: var(--radius-xs);
    cursor: pointer;
    text-align: left;
  }
  .qf-guide-pill.is-active {
    border-color: var(--accent);
    background: var(--bg-selected);
    color: var(--text-primary);
  }
  .qf-guide-content {
    flex: 1;
    overflow: auto;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: var(--text-xs);
  }
  .qf-guide-topic-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 6px;
  }
  .qf-guide-topic-head h4 {
    margin: 0;
    font-size: var(--text-sm);
  }
  .qf-guide-summary {
    margin: 0;
    color: var(--text-secondary);
  }
  .qf-guide-sec h5 {
    margin: 0 0 4px;
    color: var(--text-muted);
    font-size: 11px;
    text-transform: uppercase;
  }
  .qf-guide-sec p {
    margin: 0;
  }
  .qf-guide-code {
    margin: 0;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-base);
    border: 1px solid var(--border-subtle);
    font-family: var(--font-mono);
    font-size: 11px;
    white-space: pre-wrap;
  }
  .qf-guide-ex {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 6px;
  }
  .qf-guide-ex-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .qf-guide-ex-actions {
    display: flex;
    gap: 4px;
  }
  .qf-guide-ref {
    color: var(--text-muted);
    font-size: 11px;
  }
</style>
