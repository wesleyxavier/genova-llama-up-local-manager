import { LogLevel, ShellLine, ShellStream } from '../types/ipc';

/** Limite de segurança para arquivos importados. */
export const IMPORT_MAX_LINES = 50_000;

const EXPORTED_LINE = /^\[([^\]]+)\] \[(Stdout|Stderr|System)\] \[(Info|Warn|Error|Debug)\] ?(.*)$/;

function inferLevel(text: string): LogLevel {
  if (/\b(error|erro|fatal|failed)\b/i.test(text)) return 'error';
  if (/\b(warn|warning|aviso)\b/i.test(text)) return 'warn';
  return 'info';
}

/**
 * Converte o conteúdo de um arquivo de log em linhas de shell.
 * Aceita o formato do "Exportar .log" (`[timestamp] [Stdout] [Info] texto`) e texto cru
 * (cada linha vira uma linha `stdout`, com o nível inferido pelo texto).
 */
export function parseShellLog(content: string, profileId: string): ShellLine[] {
  const rawLines = content.split(/\r?\n/);
  if (rawLines.length > 0 && rawLines[rawLines.length - 1] === '') {
    rawLines.pop();
  }
  const kept = rawLines.length > IMPORT_MAX_LINES ? rawLines.slice(-IMPORT_MAX_LINES) : rawLines;
  const fallbackTs = new Date(0).toISOString();

  return kept.map((raw, index) => {
    const m = EXPORTED_LINE.exec(raw);
    if (m) {
      return {
        seq: index + 1,
        profile_id: profileId,
        timestamp_utc: m[1],
        stream: m[2].toLowerCase() as ShellStream,
        level: m[3].toLowerCase() as LogLevel,
        text: m[4],
      };
    }
    return {
      seq: index + 1,
      profile_id: profileId,
      timestamp_utc: fallbackTs,
      stream: 'stdout',
      level: inferLevel(raw),
      text: raw,
    };
  });
}
