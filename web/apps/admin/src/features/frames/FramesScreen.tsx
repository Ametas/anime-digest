import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { ChipRow } from '../../shared/ChipRow';
import { SureButton } from '../../shared/SureButton';
import { useArenaSettings } from '../arena';
import { FrameGrid } from './FrameGrid';
import { type FrameTest, useAskFrames, useCreateFrameTest, useFrameTest } from './hooks';
import { PickersPanel } from './PickersPanel';
import { ResultsPanel } from './ResultsPanel';
import styles from './Frames.module.css';

/** Кого спросить. Кнопка открывается, когда владелец отметил и удачные, и неудачные кадры; с первого запуска отметки закрыты. */
function AskPanel({ test }: { test: FrameTest }) {
  const { t } = useTranslation('admin');
  const [chosen, setChosen] = useState<string[]>([]);
  const models = useArenaSettings().data?.models ?? [];
  const ask = useAskFrames(test.id);
  const create = useCreateFrameTest();
  const frames = test.titles.flatMap((title) => title.frames);
  const error = (ask.error ?? create.error) as AdminError | null;
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  return (
    <Panel title={t('frames.title')} aside={t('frames.marked', { done: frames.filter((f) => f.mark).length, count: frames.length })} flow>
      <p className={styles.hint}>{t(test.asked ? 'frames.closed' : 'frames.howto')}</p>
      <ChipRow label={t('frames.models')}>
        {models.map((m) => <Chip key={m.model} pressed={chosen.includes(m.model)} disabled={test.running} onPressedChange={() => toggle(m.model)}>{m.model}</Chip>)}
      </ChipRow>
      {models.length === 0 && <p className={styles.hint}>{t('frames.noModels')}</p>}
      <div className={styles.actions}>
        <Button loading={ask.isPending || test.running} disabled={!test.ready || chosen.length === 0} onClick={() => ask.mutate(chosen)}>{t(test.asked ? 'frames.askAgain' : 'frames.ask')}</Button>
        <SureButton labels={[t('frames.new'), t('frames.newSure')]} variant="ghost" loading={create.isPending} disabled={test.running} onConfirm={() => create.mutate()} />
      </div>
      {test.running && <p className={styles.hint} role="status">{t('frames.running')}</p>}
      {error && <p className={styles.fail} role="alert">{t('frames.failed', { detail: error.message })}</p>}
    </Panel>
  );
}

function FirstTest() {
  const { t } = useTranslation('admin');
  const create = useCreateFrameTest();
  return (
    <Panel title={t('frames.title')} flow>
      <EmptyState title={t('frames.empty.title')}>{t('frames.empty.hint')}</EmptyState>
      <div className={styles.actions}><Button loading={create.isPending} onClick={() => create.mutate()}>{t('frames.create')}</Button></div>
      {create.error && <p className={styles.fail} role="alert">{t('frames.failed', { detail: create.error.message })}</p>}
    </Panel>
  );
}

/** Проверка моделей на кадрах: владелец отмечает кадры, модели выбирают лучшие, итоги показывают, кому можно доверить выбор кадра для поста. */
export function FramesScreen() {
  const { t } = useTranslation('admin');
  const q = useFrameTest();
  if (q.isPending) return <Panel title={t('frames.title')}><SkeletonRows rows={3} aria-label={t('common.loading')} /></Panel>;
  if (q.isError) return <Panel title={t('frames.title')}><p role="alert">{t('frames.loadFailed')}</p></Panel>;
  if (!q.data.test) return <><FirstTest /><PickersPanel pickers={q.data.pickers} /></>;
  return (
    <>
      <AskPanel test={q.data.test} />
      <ResultsPanel test={q.data.test} />
      <PickersPanel pickers={q.data.pickers} />
      <FrameGrid test={q.data.test} />
    </>
  );
}
