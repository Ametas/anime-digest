import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitleRow, useTitleMeta } from '../diary';
import { FOR_YOU, useTopPicks, useWhy } from '../recommendations';
import { AddToDiary } from '../search';
import { usePopularToday, useRandomTitles } from './hooks';
import { TitleBlock } from './TitleBlock';

/** «Популярное сегодня»: число зрителей называем, только если его прислал API (у нас смотрит достаточно людей). */
export function PopularBlock() {
  const { t } = useTranslation('site');
  const meta = useTitleMeta();
  const popular = usePopularToday();
  return (
    <TitleBlock title={t('home.popular.title')} aside={t('home.popular.hint')} query={popular} rows={5} empty={t('home.popular.empty')}
      row={({ title, watchers, status }) => (
        <TitleRow key={title.id} title={title} meta={watchers ? t('home.popular.watchers', { count: watchers }) : meta(title)} action={<AddToDiary title={title} status={status} />} />
      )} />
  );
}

/** «Для вас»: лучшие советы подбора с объяснением. Рекомендации выключены — блока нет. */
export function ForYouBlock() {
  const { t } = useTranslation('site');
  const meta = useTitleMeta();
  const { brief } = useWhy();
  const picks = useTopPicks();
  if (picks.error instanceof ApiError && picks.error.status === 404) return null;
  return (
    <TitleBlock title={t('home.forYou.title')} aside={t('home.forYou.hint')} query={{ isPending: picks.isPending, data: picks.data?.slice(0, FOR_YOU) }} rows={FOR_YOU} empty={t('home.forYou.empty')}
      row={(rec) => <TitleRow key={rec.title.id} title={rec.title} meta={brief(rec) ?? meta(rec.title)} action={<AddToDiary title={rec.title} status={rec.tag === 'in_plans' ? 'planned' : null} />} />}>
      <Button asChild size="sm"><Link to="/recommendations">{t('home.forYou.all')}</Link></Button>
    </TitleBlock>
  );
}

/** «Случайное»: несколько тайтлов не из дневника; другие — по кнопке. */
export function RandomBlock() {
  const { t } = useTranslation('site');
  const meta = useTitleMeta();
  const random = useRandomTitles();
  return (
    <TitleBlock title={t('home.random.title')} aside={t('home.random.hint')} query={random} rows={3} empty={t('home.random.empty')}
      row={(title) => <TitleRow key={title.id} title={title} meta={meta(title)} action={<AddToDiary title={title} />} />}>
      <Button size="sm" loading={random.isFetching} onClick={() => void random.refetch()}>{t('home.random.more')}</Button>
    </TitleBlock>
  );
}
