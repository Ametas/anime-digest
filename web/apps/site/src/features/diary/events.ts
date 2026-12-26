import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { mediaOf, wordsFor } from '../media';

export type DiaryEvent = components['schemas']['FriendEvent'];

/** Ключ перевода и параметры подписи события журнала. Поля `data` приходят необязательными: подпись не ломается, если поля нет. */
export function eventLabel(e: DiaryEvent): { key: string; values: Record<string, string | number> } {
  const data = (e.data ?? {}) as Record<string, unknown>;
  const num = (v: unknown) => (typeof v === 'number' ? v : undefined);
  switch (e.kind) {
    case 'added':
      return { key: 'profile.activity.added', values: {} };
    case 'status':
      return typeof data.to === 'string' || typeof data.status === 'string'
        ? { key: 'profile.activity.status', values: { status: String(data.to ?? data.status) } }
        : { key: 'profile.activity.statusPlain', values: {} };
    case 'progress': {
      const n = num(data.to) ?? num(data.progress);
      return n === undefined ? { key: 'profile.activity.progressPlain', values: {} } : { key: 'profile.activity.progress', values: { count: n } };
    }
    case 'rating': {
      const n = num(data.to);
      return n === undefined ? { key: 'profile.activity.ratingPlain', values: {} } : { key: 'profile.activity.rating', values: { rating: n } };
    }
    default:
      return { key: 'profile.activity.other', values: {} };
  }
}

/** Подпись события словами: «12 серий», «статус: завершено», «оценка 9». Одна для профиля и ленты друзей. */
export function useEventText() {
  const { t } = useTranslation('site');
  return (e: DiaryEvent) => {
    const l = eventLabel(e);
    const context = wordsFor(mediaOf(e.title));
    const values = l.key === 'profile.activity.status' ? { status: t(`diary.status.${l.values.status}`, { defaultValue: String(l.values.status), context }) } : l.values;
    return t(l.key, { ...values, context });
  };
}

/** «Сегодня», «вчера», «3 дня назад» и дальше короткая дата: `Intl`, без своих склонений. */
export function whenLabel(iso: string, now: Date, locale: string): string {
  const at = new Date(iso);
  const day = (d: Date) => Math.floor(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000);
  const days = day(now) - day(at);
  if (days >= 0 && days < 7) return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(-days, 'day');
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short' }).format(at);
}
