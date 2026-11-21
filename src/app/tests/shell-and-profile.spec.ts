import { describe, expect, it } from 'vitest';
import { filterShellLines } from '../components/shell-view.component';
import { ShellLine } from '../types/ipc';

describe('filterShellLines', () => {
  const sampleLines: ShellLine[] = [
    {
      seq: 1,
      profile_id: 'default',
      timestamp_utc: '2026-11-18T12:00:00Z',
      stream: 'stdout',
      level: 'info',
      text: 'HTTP server listening on 127.0.0.1:8080',
    },
    {
      seq: 2,
      profile_id: 'default',
      timestamp_utc: '2026-11-18T12:00:01Z',
      stream: 'stderr',
      level: 'error',
      text: 'prompt length 8420 exceeds configured n_ctx (4096)',
      error_category: 'context_limit_exceeded',
    },
    {
      seq: 3,
      profile_id: 'default',
      timestamp_utc: '2026-11-18T12:00:02Z',
      stream: 'stderr',
      level: 'warn',
      text: 'slot 0 warning: high kv usage',
    },
  ];

  it('filters by level and search query', () => {
    const errorsOnly = filterShellLines(sampleLines, '', 'error', true, true);
    expect(errorsOnly).toHaveLength(1);
    expect(errorsOnly[0].error_category).toBe('context_limit_exceeded');

    const searchMatch = filterShellLines(sampleLines, '8080', 'all', true, true);
    expect(searchMatch).toHaveLength(1);
    expect(searchMatch[0].seq).toBe(1);
  });

  it('filters by stdout / stderr toggles', () => {
    const stderrOnly = filterShellLines(sampleLines, '', 'all', false, true);
    expect(stderrOnly).toHaveLength(2);
    expect(stderrOnly.every((l) => l.stream === 'stderr')).toBe(true);
  });
});
