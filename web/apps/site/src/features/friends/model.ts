/**
 * Код приглашения из того, что человек вставил: сам код, команда `/start inv_<код>` или ссылка `https://t.me/<бот>?start=inv_<код>`.
 * Лишние пробелы и хвосты ссылки отбрасываются; пустое — пустая строка.
 */
export function inviteCode(raw: string): string {
  const text = raw.trim();
  const at = text.lastIndexOf('inv_');
  const code = at >= 0 ? text.slice(at + 4) : text;
  return code.split(/[\s&#?]/)[0] ?? '';
}

/** Ссылка-приглашение: через бота дневника, если его адрес известен, иначе команда для отправки боту. */
export function inviteLink(botUrl: string | null | undefined, code: string): string {
  return botUrl ? `${botUrl}?start=inv_${code}` : `/start inv_${code}`;
}
