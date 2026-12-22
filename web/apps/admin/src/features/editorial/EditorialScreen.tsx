import { useTranslation } from '@anime-hub/i18n';
import { Button, Select, SkeletonRows } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import styles from './Editorial.module.css';
import { DigestPanel } from './DigestPanel';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import { NotePanel } from './NotePanel';
import { PostsPanel } from './PostsPanel';
import { TopicsPanel } from './TopicsPanel';
import { type Rubric, useEditorial, useEditorialBusy } from './useEditorial';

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
};

/** Рубрики с запасом тем. */
const withTopics: Rubric[] = ['thoughts', 'details', 'microscope'];

const DIGEST = 'digest';

export function EditorialScreen() {
  const { t } = useTranslation('admin');
  const [section, setSection] = useState<Rubric | typeof DIGEST>('binge');
  const busy = useEditorialBusy();
  const options = [{ value: DIGEST, label: t('editorial.posts.digest') }, ...Object.entries(rubrics).map(([value, key]) => ({ value, label: t(key) }))];
  const select = <Select label={t('editorial.rubric')} value={section} options={options} disabled={busy} onValueChange={(v) => setSection(v as Rubric)} />;
  if (section === DIGEST) return <><div className={styles.bar}>{select}</div><DigestPanel /><PostsPanel key={DIGEST} /></>;
  return <RubricSection rubric={section} select={select} />;
}

function RubricSection({ rubric, select }: { rubric: Rubric; /** Выбор рубрики: стоит в одном ряду с «Обновить». */ select: ReactNode }) {
  const { t } = useTranslation('admin');
  const [dirty, setDirty] = useState(false);
  const q = useEditorial(rubric);
  const busy = useEditorialBusy();
  return (
    <>
      <div className={styles.bar}>
        {select}
        <Button variant="outline" loading={q.isFetching} disabled={busy || q.isFetching}
          onClick={() => void q.refetch()}>{t('editorial.refresh')}</Button>
      </div>
      {q.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && <>
        <SettingsPanel key={rubric} data={q.data} onDirty={setDirty} />
        {withTopics.includes(rubric) && <TopicsPanel key={`topics-${rubric}`} data={q.data} />}
        {rubric === 'note' ? <NotePanel data={q.data} /> : <GeneratePanel key={`generate-${rubric}`} rubric={rubric} model={q.data.settings.model ?? null} unsaved={dirty} />}
        <PostsPanel key={`posts-${rubric}`} posts={q.data.posts} rubric={rubric} />
      </>}
    </>
  );
}
