import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Sheet, SkeletonList } from '@anime-hub/ui';
import { TitleList, TitleRow } from '../diary';
import { useToday } from '../schedule';
import { AddToDiary } from '../search';
import { useProfile } from '../session';
import { type DigestTitle, useDigestTitles } from './hooks';
import styles from './Channel.module.css';

/** Те же три группы, что в посте: сначала то, что уже можно смотреть. */
const GROUPS = ['dub', 'aired', 'soon'] as const;
const groupOf = (t: DigestTitle, dubs: boolean): (typeof GROUPS)[number] => (t.dub && dubs ? 'dub' : t.aired || t.dub ? 'aired' : 'soon');

/** Шторка утреннего дайджеста: все тайтлы дня, каждый можно сразу добавить в дневник. */
export function DigestSheet({ id, open, onClose }: { id: number; open: boolean; onClose: () => void }) {
  const { t } = useTranslation('site');
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) onClose(); }} title={t('home.issue.title')} closeLabel={t('diary.sheet.close')} size="narrow">
      <Titles id={id} />
    </Sheet>
  );
}

function Titles({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const timeZone = useToday()?.timeZone;
  const q = useDigestTitles(id);
  // пост канала один на всех; кому русская озвучка не нужна, тем эти серии — просто вышедшие
  const dubs = useProfile().data?.ru_dubs !== false;
  if (q.isPending) return <SkeletonList rows={8} trailing aria-label={t('home.issue.loading')} />;
  if (!q.data) return <p role="alert">{t('home.issue.error')}</p>;
  if (q.data.titles.length === 0) return <p>{t('home.issue.empty')}</p>;
  const meta = (row: DigestTitle) => [
    t('home.issue.episodes', { count: row.episodes.length, list: row.episodes.join(', ') }),
    row.at && timeZone && time(row.at, timeZone),
    row.premiere && t('home.issue.premiere'),
    row.finale && t('home.issue.finale'),
  ].filter(Boolean).join(' · ');
  return (
    <div className={styles.issue}>
      {GROUPS.map((group) => {
        const rows = q.data.titles.filter((row) => groupOf(row, dubs) === group);
        return rows.length > 0 && (
          <section key={group}>
            <h3>{t(`home.issue.groups.${group}`)}</h3>
            <TitleList>
              {rows.map((row) => <TitleRow key={row.title.id} title={row.title} meta={meta(row)} action={<AddToDiary title={row.title} status={row.status} />} />)}
            </TitleList>
          </section>
        );
      })}
    </div>
  );
}
