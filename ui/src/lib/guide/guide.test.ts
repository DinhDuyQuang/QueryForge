import { describe, expect, it } from 'vitest';
import { matchGuideTopicForSql, searchGuideTopics } from './search';
import { GUIDE_TOPICS } from './topics';

describe('Offline SQL Guide (EN + VI)', () => {
  it('contains all required SQL topics with EN & VI content and docsRef', () => {
    expect(GUIDE_TOPICS.length).toBeGreaterThanOrEqual(7);
    for (const topic of GUIDE_TOPICS) {
      expect(topic.title.en.length).toBeGreaterThan(3);
      expect(topic.title.vi.length).toBeGreaterThan(3);
      expect(topic.examples.length).toBeGreaterThanOrEqual(1);
      expect(topic.docsRef.length).toBeGreaterThan(5);
    }
  });

  it('searches topics in both EN and VI', () => {
    const enHits = searchGuideTopics('lateral', 'en');
    expect(enHits[0]?.id).toBe('nested-queries');

    const viHits = searchGuideTopics('cập nhật', 'vi');
    expect(viHits.some((t) => t.id === 'update-variants')).toBe(true);
  });

  it('matches contextual guide topic from SQL cursor position', () => {
    expect(matchGuideTopicForSql('SELECT * FROM orders WHERE EXISTS (SELECT 1)', 40)?.id).toBe(
      'nested-queries',
    );
    expect(matchGuideTopicForSql('WITH c AS (SELECT 1) SELECT * FROM c', 25)?.id).toBe(
      'joins-window-cte',
    );
    expect(matchGuideTopicForSql('INSERT INTO t VALUES (1)', 15)?.id).toBe('insert-variants');
    expect(matchGuideTopicForSql('UPDATE orders SET status = 1', 15)?.id).toBe('update-variants');
    expect(matchGuideTopicForSql('DELETE FROM logs WHERE id = 1', 15)?.id).toBe('delete-variants');
  });
});
