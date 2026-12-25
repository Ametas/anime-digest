import { useTranslation } from '@anime-hub/i18n';
import { mediaOf, wordsFor } from '../media';
import type { Recommendation } from './model';

/** Фраза «почему подходит»: из фактов API (совпавшие жанры и теги, продолжение чего), а не из текста модели. */
export function useWhy() {
  const { t, i18n } = useTranslation('site');
  const list = new Intl.ListFormat(i18n.language, { style: 'long', type: 'conjunction' });
  const tagName = (m: Recommendation['matched_tags'][number]) => (m.bucket ? t(`recommendations.tags.${m.bucket}`, { tag: m.ru }) : m.ru);
  /** Одна самая понятная причина для тесных мест: главная страница, «Ваш вечер». */
  const brief = (r: Recommendation): string | null => {
    if (r.tag === 'sequel') return t(r.in_progress ? 'recommendations.why.brief.sequelWatching' : 'recommendations.why.brief.sequel', { context: wordsFor(mediaOf(r.title)) });
    if (r.similar_to[0]) return t('recommendations.why.brief.similar', { title: r.similar_to[0] });
    if (r.watched_with) return t('recommendations.why.brief.watchedWith', { name: r.watched_with, context: wordsFor(mediaOf(r.title)) });
    if (r.original_of) return t('recommendations.why.brief.original', { name: r.original_of });
    const favourite = r.matched_genres.length > 0 ? r.matched_genres : r.matched_tags.map(tagName);
    return favourite.length > 0 ? t('recommendations.why.brief.favourite', { list: list.format(favourite.slice(0, 2)) }) : null;
  };
  const full = (r: Recommendation): string | null => {
    if (r.tag === 'sequel' && r.after) return t(r.in_progress ? 'recommendations.why.sequelWatching' : 'recommendations.why.sequel', { name: r.after.name, context: wordsFor(mediaOf(r.title)) });
    const context = wordsFor(mediaOf(r.title));
    const parts = [
      r.original_of ? t('recommendations.why.original', { name: r.original_of }) : null,
      r.watched_with ? t('recommendations.why.watchedWith', { name: r.watched_with, context }) : null,
      r.similar_to.length > 0 ? t('recommendations.why.similar', { titles: list.format(r.similar_to), context }) : null,
      r.matched_genres.length > 0 ? t('recommendations.why.genres', { genres: list.format(r.matched_genres) }) : null,
      // у тега-уровня подпись корзины («Фансервис: высокий») собираем здесь, как и все тексты
      r.matched_tags.length > 0 ? t('recommendations.why.tags', { tags: list.format(r.matched_tags.map(tagName)) }) : null,
    ].filter(Boolean);
    if (parts.length > 0) return parts.join(' ');
    if ((r.title.score ?? 0) >= 7.5) return t('recommendations.why.score', { score: r.title.score?.toFixed(1) });
    return null;
  };
  return { full, brief };
}
