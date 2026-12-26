import { useTranslation } from '@anime-hub/i18n';
import { whenLabel } from '../diary';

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

/** Время отметки: «21:40». */
export const timeLabel = (iso: string, locale: string) => new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(new Date(iso));

/** «Сегодня в 21:40», «вчера в 14:02», раньше — только день. */
export function useActiveLabel(): (iso: string) => string {
  const { t, i18n } = useTranslation('site');
  return (iso) => {
    const now = new Date();
    const day = whenLabel(iso, now, i18n.language);
    const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    return new Date(iso) >= yesterday ? t('friends.card.active', { day, time: timeLabel(iso, i18n.language) }) : day;
  };
}

/** Лента по дням в порядке самой ленты (новое сверху): соседние события одного дня — под одним заголовком. */
export function byDay<T extends { event: { at: string } }>(items: readonly T[], now: Date, locale: string): { day: string; items: T[] }[] {
  const days: { day: string; items: T[] }[] = [];
  for (const item of items) {
    const day = whenLabel(item.event.at, now, locale);
    const last = days.at(-1);
    if (last?.day === day) last.items.push(item);
    else days.push({ day, items: [item] });
  }
  return days;
}
