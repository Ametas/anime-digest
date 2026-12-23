import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Panel, SkeletonList } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitleList, TitleRow, useTitleMeta, useWatching } from '../diary';
import { FOR_YOU, useTopPicks } from '../recommendations';
import { episodeLabel, SlotAction, useSchedule, useToday } from '../schedule';
import { AddToDiary } from '../search';
import styles from './Evening.module.css';
import { evening, type EveningRow } from './model';

/** «Ваш вечер» на главной: что посмотреть сегодня именно этому человеку. Собирается из его расписания и дневника, без модели. */
export function EveningCard() {
  const { t } = useTranslation('site');
  const now = useToday();
  return (
    <Panel flow title={t('home.evening.title')} aside={t('home.evening.hint')}>
      {now ? <Tonight today={now.today} timeZone={now.timeZone} /> : <SkeletonList rows={3} trailing aria-label={t('home.evening.loading')} />}
    </Panel>
  );
}

function Tonight({ today, timeZone }: { today: string; timeZone: string }) {
  const { t } = useTranslation('site');
  const schedule = useSchedule(today, today);
  const watching = useWatching();
  if (schedule.isPending || watching.isPending) return <SkeletonList rows={3} trailing aria-label={t('home.evening.loading')} />;
  if (!schedule.data && !watching.data) return <p role="alert">{t('home.evening.error')}</p>;
  const rows = evening(schedule.data?.days.find((d) => d.date === today)?.items ?? [], watching.data ?? [], today, new Date());
  return (
    <>
      {rows.length > 0 ? <TitleList>{rows.map((row) => <Row key={row.title.id} row={row} timeZone={timeZone} />)}</TitleList> : <Idle />}
      {/* одна половина не загрузилась: показываем вторую, но не выдаём её за полный список */}
      {!schedule.data ? <p role="note">{t('schedule.error')}</p> : schedule.data.approximate && <p role="note">{t('schedule.approximate')}</p>}
    </>
  );
}

function Row({ row, timeZone }: { row: EveningRow; timeZone: string }) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const episode = episodeLabel(row.episode);
  const meta = [
    row.kind === 'soon' ? (row.at ? t('home.evening.soonAt', { episode, time: time(row.at, timeZone) }) : t('home.evening.soon', { episode })) : t(`home.evening.${row.kind}`, { episode }),
    row.dub && t('home.evening.dub'),
    row.status === 'watching' && row.behind > 1 && t('home.evening.behind', { count: row.behind }),
  ].filter(Boolean).join(' · ');
  // отмечаем следующую по порядку серию: отставший не перепрыгнет сразу к сегодняшней
  const next = { title: row.title, status: row.status, progress: row.progress, episode: row.progress + 1 };
  return <TitleRow title={row.title} meta={meta} action={row.kind === 'soon' && row.status ? undefined : <SlotAction item={next} />} />;
}

/** Смотреть нечего: один совет из подбора, а без него — путь в поиск. */
function Idle() {
  const { t } = useTranslation('site');
  const titleMeta = useTitleMeta();
  const picks = useTopPicks();
  // первые советы стоят рядом, в блоке «Для вас»: здесь берём следующий, чтобы не повторяться
  const pick = picks.data?.[FOR_YOU] ?? picks.data?.[0];
  if (picks.isLoading) return <SkeletonList rows={1} trailing aria-label={t('home.evening.loading')} />;
  if (!pick) {
    return (
      <>
        <p>{t('home.evening.empty')}</p>
        <Button asChild size="sm" className={styles.search}><Link to="/search">{t('diary.continue.openSearch')}</Link></Button>
      </>
    );
  }
  const { title } = pick;
  return (
    <>
      <p>{t('home.evening.idle')}</p>
      <TitleList><TitleRow title={title} meta={titleMeta(title)} action={<AddToDiary title={title} status={pick.tag === 'in_plans' ? 'planned' : null} />} /></TitleList>
    </>
  );
}
