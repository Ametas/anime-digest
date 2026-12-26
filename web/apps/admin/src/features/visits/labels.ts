import { useTranslation } from '@anime-hub/i18n';
import type { VisitRow } from './hooks';

/** Названия кодов из API: страницы, источники, действия, страны, устройства. Неизвестный код показываем как есть. */
export function useLabels() {
  const { t, i18n } = useTranslation('admin');
  const regions = new Intl.DisplayNames(i18n.language, { type: 'region' });
  const named = (group: string) => (code: string) => t(`visits.${group}.${code}`, { defaultValue: code });
  const page = (code: string) => t(`visits.pages.${code === '/' ? 'home' : code.slice(1).replace('/:id', 'One')}`, { defaultValue: code });
  return {
    page,
    source: named('sources'),
    action: named('actions'),
    device: named('devices'),
    /** Как назвать посетителя: имя, Telegram id или «Гость a1b2». */
    person: (v: Pick<VisitRow, 'name' | 'telegram_id' | 'guest'>) => v.name ?? (v.telegram_id ? String(v.telegram_id) : t('visits.guestNo', { no: v.guest })),
    other: (code: string) => (code === 'other' ? t('visits.unknown') : code),
    country: (code: string) => (code === '?' ? t('visits.unknown') : (regions.of(code) ?? code)),
  };
}
