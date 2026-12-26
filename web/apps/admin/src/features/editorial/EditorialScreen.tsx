import { useTranslation } from '@anime-hub/i18n';
import { Button, Segmented, Select, SkeletonRows } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import styles from './Editorial.module.css';
import { DigestPanel } from './DigestPanel';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import { MemorySheet } from './memory/MemorySheet';
import { NotePanel } from './NotePanel';
import { PostsPanel } from './PostsPanel';
import { ScheduleSheet } from './schedule/ScheduleSheet';
import { TodayLine } from './schedule/TodayLine';
import { TopicsPanel } from './TopicsPanel';
import { type Channel, type Rubric, twin, useEditorial, useEditorialBusy } from './useEditorial';

// По дням недели. Новый код рубрики без подписи не пройдёт проверку типов.
const rubrics: Record<Rubric, string> = {
  focus: 'editorial.rubrics.focus',
  details: 'editorial.rubrics.details',
  hidden: 'editorial.rubrics.hidden',
  thoughts: 'editorial.rubrics.thoughts',
  weekend: 'editorial.rubrics.weekend',
  binge: 'editorial.rubrics.binge',
  microscope: 'editorial.rubrics.microscope',
  recap: 'editorial.rubrics.recap',
  news: 'editorial.rubrics.news',
  note: 'editorial.rubrics.note',
  manga_after: 'editorial.rubrics.manga_after',
  manga_details: 'editorial.rubrics.manga_details',
  manga_hidden: 'editorial.rubrics.manga_hidden',
  manga_thoughts: 'editorial.rubrics.manga_thoughts',
  manga_weekend: 'editorial.rubrics.manga_weekend',
  manga_microscope: 'editorial.rubrics.manga_microscope',
  manga_recap: 'editorial.rubrics.manga_recap',
  manga_news: 'editorial.rubrics.manga_news',
  manga_chapters: 'editorial.rubrics.manga_chapters',
  manga_note: 'editorial.rubrics.manga_note',
};

const channelOf = (rubric: string): Channel => (rubric.startsWith('manga_') ? 'manga' : 'anime');
/** С чего открывается канал. */
const START: Record<Channel, Rubric> = { anime: 'binge', manga: 'manga_chapters' };

/** Рубрики с запасом тем. */
const withTopics = ['thoughts', 'details', 'microscope'];

const DIGEST = 'digest';

export function EditorialScreen() {
  const { t } = useTranslation('admin');
  const [section, setSection] = useState<Rubric | typeof DIGEST>('binge');
  const busy = useEditorialBusy();
  const [planning, setPlanning] = useState(false);
  const [recalling, setRecalling] = useState(false);
  const channel = channelOf(section);
  const options = [
    ...(channel === 'anime' ? [{ value: DIGEST, label: t('editorial.posts.digest') }] : []),
    ...Object.entries(rubrics).filter(([value]) => channelOf(value) === channel).map(([value, key]) => ({ value, label: t(key) })),
  ];
  const switcher = (
    <Segmented size="sm" aria-label={t('editorial.channel.label')} value={channel} onValueChange={(v) => { if (!busy) setSection(START[v]); }}
      options={(['anime', 'manga'] as const).map((value) => ({ value, label: t(`editorial.channel.${value}`) }))} />
  );
  const select = <Select label={t('editorial.rubric')} value={section} options={options} disabled={busy} onValueChange={(v) => setSection(v as Rubric)} />;
  const plan = () => setPlanning(true);
  const head = <>{switcher}{select}<Button variant="fill" onClick={plan}>{t('editorial.plan.button')}</Button><Button onClick={() => setRecalling(true)}>{t('editorial.memory.button')}</Button></>;
  return (
    <>
      {section === DIGEST
        ? <><div className={styles.bar}>{head}</div><TodayLine channel={channel} /><DigestPanel onSchedule={plan} /><PostsPanel key={DIGEST} /></>
        : <RubricSection channel={channel} rubric={section} head={head} onSchedule={plan} />}
      <ScheduleSheet key={`plan-${channel}`} channel={channel} open={planning} onOpenChange={setPlanning} onOpenRubric={setSection} />
      <MemorySheet channel={channel} open={recalling} onOpenChange={setRecalling} />
    </>
  );
}

function RubricSection({ channel, rubric, head, onSchedule }: { channel: Channel; rubric: Rubric; /** Выбор рубрики и «Расписание»: стоят в одном ряду с «Обновить». */ head: ReactNode; onSchedule: () => void }) {
  const { t } = useTranslation('admin');
  const [dirty, setDirty] = useState(false);
  const q = useEditorial(rubric);
  const busy = useEditorialBusy();
  return (
    <>
      <div className={styles.bar}>
        {head}
        <Button variant="outline" loading={q.isFetching} disabled={busy || q.isFetching}
          onClick={() => void q.refetch()}>{t('editorial.refresh')}</Button>
      </div>
      <TodayLine channel={channel} />
      {q.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && <>
        <SettingsPanel key={rubric} data={q.data} onDirty={setDirty} onSchedule={onSchedule} />
        {withTopics.includes(twin(rubric)) && <TopicsPanel key={`topics-${rubric}`} data={q.data} />}
        {twin(rubric) === 'note' ? <NotePanel key={rubric} channel={channel} data={q.data} /> : <GeneratePanel key={`generate-${rubric}`} rubric={rubric} model={q.data.settings.model ?? null} unsaved={dirty} />}
        <PostsPanel key={`posts-${rubric}`} posts={q.data.posts} rubric={rubric} />
      </>}
    </>
  );
}
