import { describe, expect, it } from 'vitest';
import type { ExportJobRequest } from '../ipc/bindings/ExportJobRequest';

describe('Transfer profile serialization (P8-T06)', () => {
  it('round-trips ExportJobRequest JSON profile cleanly', () => {
    const profile: ExportJobRequest = {
      session_id: 's1',
      schema: 'qf_test',
      tables: ['orders'],
      where_clause: 'id > 10',
      format: 'sql',
      content_mode: 'structure_and_data',
      target: { kind: 'single_file', path: 'C:/tmp/out.sql.gz' },
      gzip: true,
      sql_opts: {
        include_drop: true,
        create_schema: false,
        insert_mode: 'INSERT',
        max_packet_bytes: 1048576,
        include_views: true,
        include_routines: true,
        include_triggers: true,
        include_events: true,
        strip_definer_views: true,
        strip_definer_routines: true,
        strip_definer_triggers: false,
        strip_definer_events: false,
      },
      csv_opts: {
        delimiter: ',',
        quote_char: '"',
        include_header: true,
        line_ending: '\n',
        null_token: '',
        utf8_bom: false,
      },
      json_opts: {
        pretty: true,
        ndjson: false,
        wrap_metadata: false,
      },
      continue_on_error: false,
    };

    const parsed = JSON.parse(JSON.stringify(profile)) as ExportJobRequest;
    expect(parsed.schema).toBe('qf_test');
    expect(parsed.sql_opts.strip_definer_views).toBe(true);
    expect(parsed.gzip).toBe(true);
  });
});
