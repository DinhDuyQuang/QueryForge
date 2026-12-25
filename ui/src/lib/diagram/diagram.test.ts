import { describe, expect, it } from 'vitest';
import type { DiagramGraph } from '../ipc/bindings/DiagramGraph';
import { buildDiagramSvg, computeGridPositions } from './layout-client';

describe('Database Diagram layout & SVG export', () => {
  it('computes grid positions for 500 tables well under 3s', () => {
    const tables = Array.from({ length: 500 }, (_, i) => ({
      id: `sakila.tbl_${i}`,
      schema: 'sakila',
      name: `tbl_${i}`,
      columns: [
        {
          name: 'id',
          column_type: 'bigint',
          is_pk: true,
          is_nullable: false,
          is_unique: true,
          is_fk: false,
        },
      ],
    }));

    const start = performance.now();
    const pos = computeGridPositions(tables);
    const elapsed = performance.now() - start;

    expect(Object.keys(pos)).toHaveLength(500);
    expect(elapsed).toBeLessThan(1000);
  });

  it('generates valid SVG with tables and orthogonal FK edges', () => {
    const graph: DiagramGraph = {
      schemas: ['qf_test'],
      tables: [
        {
          id: 'qf_test.orders',
          schema: 'qf_test',
          name: 'orders',
          columns: [
            {
              name: 'id',
              column_type: 'bigint',
              is_pk: true,
              is_nullable: false,
              is_unique: true,
              is_fk: false,
            },
          ],
        },
        {
          id: 'qf_test.order_items',
          schema: 'qf_test',
          name: 'order_items',
          columns: [
            {
              name: 'order_id',
              column_type: 'bigint',
              is_pk: false,
              is_nullable: false,
              is_unique: false,
              is_fk: true,
            },
          ],
        },
      ],
      edges: [
        {
          id: 'fk_1',
          constraint_name: 'fk_order',
          source_schema: 'qf_test',
          source_table: 'order_items',
          source_columns: ['order_id'],
          target_schema: 'qf_test',
          target_table: 'orders',
          target_columns: ['id'],
          cardinality: 'one_to_many',
          is_optional: false,
        },
      ],
    };
    const pos = computeGridPositions(graph.tables);
    const svg = buildDiagramSvg(graph, pos);
    expect(svg).toContain('<svg');
    expect(svg).toContain('qf_test.orders');
    expect(svg).toContain('<path');
  });
});
