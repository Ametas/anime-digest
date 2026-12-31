import { ApiError } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, FormGrid, Panel, Select, SettingRow, SkeletonRows, toast } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import { SureButton } from '../../shared/SureButton';
import { DigestChoice } from '../models';
import styles from './Editorial.module.css';
import { toClock } from './schedule/plan';
import { useSchedule } from './schedule/useSchedule';
import { busy, type DigestStatus, useDigest, usePublishDigest, useTestDigest, useUpdateDigest } from './useDigest';

const AUTO = 'auto';
const authors = ['Ая', 'Юки', 'Кай', 'Рэй'];

function AuthorSelect({ value, onChange }: { value: string; onChange: (next: string) => void }) {
  const { t } = useTranslation('admin');
  return <Select label={t('digest.author')} value={value} onValueChange={onChange}
    options={[{ value: AUTO, label: t('digest.auto') }, ...authors.map((name) => ({ value: name, label: name }))]} />;
}

/** Сегодняшний выпуск: пока его нет в канале — опубликовать, после выхода — обновить прямо в канале. */
function TodayPanel({ data }: { data: DigestStatus }) {
  const { t } = useTranslation('admin');
  const [author, setAuthor] = useState(AUTO);
  const publish = usePublishDigest();
  const update = useUpdateDigest();
  const state = data.daily_state;
  const live = state === 'published';
  const failed = (conflict: string) => (e: Error) => toast.error(t(e instanceof ApiError && e.status === 409 ? conflict : 'digest.error'));
  const change = (rewrite: boolean) => update.mutate({ rewrite }, {
    onSuccess: () => toast.success(t(rewrite ? 'digest.rewriteSent' : 'digest.refreshSent')),
    onError: failed(rewrite ? 'digest.updateConflict' : 'digest.refreshConflict'),
  });
  return (
    <Panel title={t('digest.today')} flow>
      <Cluster>
        <Badge tone={live ? 'ok' : busy(state) ? 'lav' : 'off'}>{t(state ? `digest.state.${state}` : 'digest.none')}</Badge>
      </Cluster>
      {live ? (
        <>
          <Cluster>
            <Button variant="fill" loading={update.isPending && !update.variables.rewrite} disabled={update.isPending} onClick={() => change(false)}>{t('digest.refresh')}</Button>
            <Button variant="outline" loading={update.isPending && update.variables.rewrite} disabled={update.isPending} onClick={() => change(true)}>{t('digest.rewrite')}</Button>
          </Cluster>
          <p>{t('digest.updateHint')}</p>
        </>
      ) : (
        <>
          <FormGrid aria-label={t('digest.publish')} onSubmit={(event) => event.preventDefault()}
            actions={<SureButton variant="fill" loading={publish.isPending} labels={[t('digest.publish'), t('digest.publishSure')]}
              onConfirm={() => publish.mutate({ author: author === AUTO ? null : author }, { onSuccess: () => toast.success(t('digest.publishSent')), onError: failed('digest.publishConflict') })} />}>
            <AuthorSelect value={author} onChange={setAuthor} />
          </FormGrid>
          <p>{t('digest.publishHint')}</p>
        </>
      )}
    </Panel>
  );
}

function SettingsPanel({ data, onSchedule }: { data: DigestStatus; onSchedule: () => void }) {
  const { t } = useTranslation('admin');
  const schedule = useSchedule('anime');
  const at = toClock(data.publish_minute);
  return (
    <Panel title={t('digest.settings')} flow>
      <SettingRow title={t('digest.scheduleTitle')} hint={data.enabled
        ? t(data.auto ? 'digest.scheduleAuto' : 'digest.schedule', { at, preview: toClock(data.publish_minute - 20), end: toClock(data.publish_minute + 60) })
        : t('digest.scheduleOff')}>
        <Button aria-label={t('editorial.plan.changeLabel')} onClick={onSchedule}>{t('editorial.plan.change')}</Button>
      </SettingRow>
      {schedule.data && <DigestChoice models={schedule.data.models} />}
    </Panel>
  );
}

function TestPanel({ data }: { data: DigestStatus }) {
  const { t } = useTranslation('admin');
  const [day, setDay] = useState('');
  const [author, setAuthor] = useState(AUTO);
  const test = useTestDigest();
  return (
    <Panel title={t('digest.testTitle')} flow>
      <p>{t('digest.hint')}</p>
      <FormGrid aria-label={t('digest.test')} onSubmit={(event) => {
        event.preventDefault();
        if (test.isPending) return;
        test.mutate({ day: day || null, author: author === AUTO ? null : author }, { onSuccess: () => toast.success(t('digest.sent')), onError: () => toast.error(t('digest.error')) });
      }} actions={<Button type="submit" variant="outline" loading={test.isPending}>{t('digest.test')}</Button>}>
        <Field label={t('digest.day')} type="date" value={day} onChange={(e) => setDay(e.target.value)} />
        <AuthorSelect value={author} onChange={setAuthor} />
      </FormGrid>
      {data.test_state && <p role="status">{t('digest.last')} · {t(`digest.state.${data.test_state}`)}
        {data.test_seconds != null && <> · {t('digest.duration', { seconds: data.test_seconds })}</>}
      </p>}
      {data.test_state === 'tested' && <p>{t(data.test_generated ? 'digest.generated' : 'digest.template')}</p>}
      {data.preview && <p className={styles.caption}>{data.preview}</p>}
    </Panel>
  );
}

/** Состояние дайджеста один раз загружено: дальше решает, что из него показать. */
function WithDigest({ children }: { children: (data: DigestStatus) => ReactNode }) {
  const { t } = useTranslation('admin');
  const q = useDigest();
  if (q.isPending) return <SkeletonRows rows={5} aria-label={t('common.loading')} />;
  if (!q.data) return <p role="alert">{t('digest.error')}</p>;
  return <>{children(q.data)}</>;
}

/** Утренний дайджест: сегодняшний выпуск, расписание с моделью и тесты. */
export function DigestPanel({ onSchedule }: { onSchedule: () => void }) {
  return <WithDigest>{(data) => <><TodayPanel data={data} /><SettingsPanel data={data} onSchedule={onSchedule} /><TestPanel data={data} /></>}</WithDigest>;
}

/** Только запуск: сегодняшний выпуск и тест. Для сборки из списка выпусков. */
export function DigestRun() {
  return <WithDigest>{(data) => <><TodayPanel data={data} /><TestPanel data={data} /></>}</WithDigest>;
}
