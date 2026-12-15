import { describe, expect, it } from 'vitest';
import { IMPORT_MAX_LINES, parseShellLog } from '../services/shell-log-parser';

describe('parseShellLog', () => {
  it('lê o formato do Exportar .log', () => {
    const lines = parseShellLog(
      '[2026-12-15T10:00:00Z] [Stderr] [Warn] n_ctx menor que o esperado\n',
      'p1',
    );
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatchObject({
      seq: 1,
      profile_id: 'p1',
      timestamp_utc: '2026-12-15T10:00:00Z',
      stream: 'stderr',
      level: 'warn',
      text: 'n_ctx menor que o esperado',
    });
  });

  it('trata texto cru como stdout e infere o nível', () => {
    const lines = parseShellLog('llama_model_load: error loading model\r\nslot 0 ok', 'p1');
    expect(lines.map((l) => [l.stream, l.level])).toEqual([
      ['stdout', 'error'],
      ['stdout', 'info'],
    ]);
    expect(lines[1].text).toBe('slot 0 ok');
  });

  it('mantém apenas as últimas linhas acima do limite', () => {
    const content = Array.from({ length: IMPORT_MAX_LINES + 5 }, (_, i) => `linha ${i}`).join('\n');
    const lines = parseShellLog(content, 'p1');
    expect(lines).toHaveLength(IMPORT_MAX_LINES);
    expect(lines[lines.length - 1].text).toBe(`linha ${IMPORT_MAX_LINES + 4}`);
  });
});
