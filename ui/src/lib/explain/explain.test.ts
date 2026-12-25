import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { QueryAnalysisReport } from '../ipc/bindings/QueryAnalysisReport';
import VisualExplainPanel from './VisualExplainPanel.svelte';

describe('VisualExplainPanel', () => {
  it('renders empty state when no report is provided', () => {
    render(VisualExplainPanel, { props: { report: null } });
    expect(screen.getByText(/No query analysis yet|Chưa có phân tích/i)).toBeTruthy();
  });

  it('renders plan cost, tabular & findings tabs for a report', () => {
    const report: QueryAnalysisReport = {
      sql: 'SELECT * FROM orders',
      mode: 'json',
      server_version: '8.4.0',
      supports_tree: true,
      supports_analyze: true,
      elapsed_ms: 12n,
      total_cost: 42.5,
      root: {
        id: 'n1',
        node_type: 'query_block',
        table_name: null,
        access_type: null,
        possible_keys: [],
        key: null,
        key_length: null,
        used_key_parts: [],
        rows_examined: null,
        rows_produced: null,
        filtered: null,
        read_cost: null,
        eval_cost: null,
        prefix_cost: 42.5,
        using_filesort: false,
        using_temporary: false,
        attached_condition: null,
        dependent: false,
        actual_time_ms: null,
        actual_rows: null,
        actual_loops: null,
        children: [
          {
            id: 'n2',
            node_type: 'table',
            table_name: 'orders',
            access_type: 'ALL',
            possible_keys: [],
            key: null,
            key_length: null,
            used_key_parts: [],
            rows_examined: 500n,
            rows_produced: 500n,
            filtered: 100,
            read_cost: 10,
            eval_cost: 5,
            prefix_cost: 42.5,
            using_filesort: false,
            using_temporary: false,
            attached_condition: null,
            dependent: false,
            actual_time_ms: null,
            actual_rows: null,
            actual_loops: null,
            children: [],
          },
        ],
      },
      tabular_rows: [
        {
          id: 1,
          select_type: 'SIMPLE',
          table: 'orders',
          access_type: 'ALL',
          possible_keys: '',
          key: '',
          key_len: '',
          rows: 500n,
          filtered: 100,
          extra: '',
        },
      ],
      raw_json: '{"query_block":{}}',
      raw_tree: null,
      findings: [
        {
          rule_id: 'R01_FULL_TABLE_SCAN',
          severity: 'warning',
          title: 'Full table scan on orders',
          description: 'Scanning 500 rows',
          suggestion: 'Add an index',
          node_id: 'n2',
          table_name: 'orders',
          docs_ref: 'MySQL 8.0 Ref Manual',
        },
      ],
      index_recommendations: [],
      stats: null,
      warnings: [],
    };

    render(VisualExplainPanel, { props: { report } });
    expect(screen.getByText(/42\.50/)).toBeTruthy();
    expect(screen.getByText(/\(1\)/)).toBeTruthy();
  });
});
