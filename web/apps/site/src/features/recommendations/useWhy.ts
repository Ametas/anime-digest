import { useTranslation } from '@anime-hub/i18n';
import type { Recommendation } from './model';

/** Фраза «почему подходит»: из фактов API (совпавшие жанры и теги, продолжение чего), а не из текста модели. */
export function useWhy() {
  const { t, i18n } = useTranslation('site');
  const list = new Intl.ListFormat(i18n.language, { style: 'long', type: 'conjunction' });
  return (r: Recommendation): string | null => {
    if (r.tag === 'sequel' && r.after) return t(r.in_progress ? 'recommendations.why.sequelWatching' : 'recommendations.why.sequel', { name: r.after.name });
    const parts = [
      r.watched_with ? t('recommendations.why.watchedWith', { name: r.watched_with }) : null,
      r.similar_to.length > 0 ? t('recommendations.why.similar', { titles: list.format(r.similar_to) }) : null,
      r.matched_genres.length > 0 ? t('recommendations.why.genres', { genres: list.format(r.matched_genres) }) : null,
      // у тега-уровня подпись корзины («Фансервис: высокий») собираем здесь, как и все тексты
      r.matched_tags.length > 0 ? t('recommendations.why.tags', { tags: list.format(r.matched_tags.map((m) => (m.bucket ? t(`recommendations.tags.${m.bucket}`, { tag: m.ru }) : m.ru))) }) : null,
    ].filter(Boolean);
    if (parts.length > 0) return parts.join(' ');
    if ((r.title.score ?? 0) >= 7.5) return t('recommendations.why.score', { score: r.title.score?.toFixed(1) });
    return null;
  };
}
