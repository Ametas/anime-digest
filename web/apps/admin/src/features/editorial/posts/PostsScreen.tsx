import { useTranslation } from '@anime-hub/i18n';
import { Button, Select, Sheet, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { Screen } from '../../../shared/Screen';
import { ChannelSwitch, useChannel } from '../ChannelSwitch';
import { DigestRun } from '../DigestPanel';
import styles from '../Editorial.module.css';
import { NotePanel } from '../NotePanel';
import { type Code, DIGEST, rubricOptions, START } from '../rubrics';
import { GeneratePanel } from '../SettingsPanel';
import { type Channel, type Rubric, twin, useEditorial } from '../useEditorial';
import { PostsBoard } from './PostsBoard';

/** Сборка любой рубрики не выходя из списка выпусков: результат появится в нём же. */
function Build({ channel }: { channel: Channel }) {
  const { t } = useTranslation('admin');
  const [code, setCode] = useState<Code>(START[channel]);
  return (
    <div className={styles.post}>
      <Select label={t('editorial.rubric')} value={code} onValueChange={(v) => setCode(v as Code)}
        options={rubricOptions(t).filter((r) => r.channel === channel && twin(r.value) !== 'note')} />
      {code === DIGEST ? <DigestRun /> : <RubricBuild key={code} rubric={code} />}
    </div>
  );
}

function RubricBuild({ rubric }: { rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const q = useEditorial(rubric);
  if (q.isPending) return <SkeletonRows rows={3} aria-label={t('common.loading')} />;
  if (!q.data) return <p role="alert">{t('editorial.error')}</p>;
  return <GeneratePanel rubric={rubric} model={q.data.settings.model ?? null} />;
}

function Note({ channel }: { channel: Channel }) {
  const { t } = useTranslation('admin');
  const q = useEditorial(channel === 'manga' ? 'manga_note' : 'note');
  if (q.isPending) return <SkeletonRows rows={5} aria-label={t('common.loading')} />;
  if (!q.data) return <p role="alert">{t('editorial.error')}</p>;
  return <NotePanel channel={channel} data={q.data} />;
}

/** «Выпуски»: вся история канала с отбором, свой пост и сборка вручную. */
export function PostsScreen() {
  const { t } = useTranslation('admin');
  const channel = useChannel();
  const [sheet, setSheet] = useState<'build' | 'note' | null>(null);
  return (
    <Screen actions={<>
      <ChannelSwitch />
      <Button size="sm" onClick={() => setSheet('note')}>{t('editorial.rubrics.note')}</Button>
      <Button size="sm" variant="fill" onClick={() => setSheet('build')}>{t('editorial.generate.open')}</Button>
    </>}>
      <PostsBoard key={channel} channel={channel} />
      <Sheet open={sheet !== null} onOpenChange={(open) => !open && setSheet(null)} size="narrow" closeLabel={t('editorial.post.close')}
        title={t(sheet === 'note' ? 'editorial.rubrics.note' : 'editorial.generate.open')}>
        {sheet === 'build' && <Build channel={channel} />}
        {sheet === 'note' && <Note channel={channel} />}
      </Sheet>
    </Screen>
  );
}
