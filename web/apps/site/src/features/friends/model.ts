/**
 * Код приглашения из того, что человек вставил: сам код, команда `/start inv_<код>` или ссылка (`…?start=inv_<код>` в бота, `…_inv-<код>` в миниапп).
 * Лишние пробелы и хвосты ссылки отбрасываются; пустое — пустая строка.
 */
export function inviteCode(raw: string): string {
  const text = raw.trim();
  const at = Math.max(text.lastIndexOf('inv_'), text.lastIndexOf('inv-'));
  const code = at >= 0 ? text.slice(at + 4) : text;
  return code.split(/[\s&#?]/)[0] ?? '';
}

export interface InviteTargets {
  /** Миниапп хаба, если включён. */
  app?: string | null;
  /** Бот дневника. */
  bot?: string | null;
}

/** Ссылка-приглашение: в миниапп, где сразу видно, кто зовёт; без него — в бота дневника, а если и он неизвестен — команда для отправки боту. */
export function inviteLink({ app, bot }: InviteTargets, code: string): string {
  if (app) return `${app}=friends_invite_inv-${code}`;
  return bot ? `${bot}?start=inv_${code}` : `/start inv_${code}`;
}
