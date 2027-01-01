import { useTranslation } from '@anime-hub/i18n';
import type { CommandOption, CommandRow, CommandValues } from './model';

type Place = Pick<CommandOption, 'season' | 'part' | 'year'>;

/** Подписи карточек и вопросов: одни и те же слова в черновике, вариантах и итогах. */
export function useCommandText() {
  const { t } = useTranslation('site');
  const episodes = (progress: number, total?: number | null) => (total ? t('commands.ratio', { progress, count: total }) : t('commands.episodes', { count: progress }));
  const place = ({ season, part, year }: Place) =>
    [season != null && t('commands.season', { season }), part != null && t('commands.part', { part }), year].filter(Boolean).join(' · ');
  return {
    episodes,
    place,
    option: (o: CommandOption) =>
      [place(o), o.in_diary ? t(`diary.status.${o.in_diary}`) : t('commands.absent'), o.in_diary && o.progress ? episodes(o.progress, o.episodes_total) : o.episodes_total && t('commands.episodes', { count: o.episodes_total })].filter(Boolean).join(' · '),
    /** «14 из 28 серий · Смотрю · ★ 8». */
    values: (v: CommandValues, row: CommandRow) =>
      [v.status !== 'planned' && episodes(v.progress, row.episodes_total), t(`diary.status.${v.status}`), v.rating != null && t('diary.rating.entry', { value: v.rating })].filter(Boolean).join(' · '),
  };
}
