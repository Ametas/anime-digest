import { ApiError, type components } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Panel, Select, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { adminApi } from '../../api';
import { Cluster } from '../../shared/Cluster';
import { SureButton } from '../../shared/SureButton';
import styles from './DigestPanel.module.css';

const queryKey = ['admin', 'channel', 'digest'];
const authors = ['Ая', 'Юки', 'Кай', 'Рэй'];

export function DigestPanel() {
  const { t } = useTranslation('admin');
  const qc = useQueryClient();
  const [day, setDay] = useState('');
  const [author, setAuthor] = useState('auto');
  const q = useQuery({
    queryKey,
    queryFn: async () => (await adminApi.GET('/v1/admin/channel/digest')).data!,
    refetchInterval: ({ state }) => {
      const current = state.data;
      if (['queued', 'preparing', 'ready', 'testing'].includes(current?.test_state ?? '')) return 5000;
      if (['queued', 'preparing', 'ready', 'reviewing', 'publishing', 'edit_ready'].includes(current?.daily_state ?? '')) return 5000;
      return current?.enabled ? 300_000 : false;
    },
  });
  const update = (data: components['schemas']['DigestStatus']) => qc.setQueryData(queryKey, data);
  const onError = () => toast(t('digest.error'));
  const save = useMutation({
    mutationFn: async (enabled: boolean) => (await adminApi.PUT('/v1/admin/channel/digest', { body: { enabled } })).data!,
    onSuccess: update, onError,
  });
  const test = useMutation({
    mutationFn: async () => (await adminApi.POST('/v1/admin/channel/digest/test', {
      body: { day: day || null, author: author === 'auto' ? null : author },
    })).data!,
    onSuccess: (data) => { update(data); toast(t('digest.sent')); }, onError,
  });
  const publish = useMutation({
    mutationFn: async () => (await adminApi.POST('/v1/admin/channel/digest/publish', {
      body: { author: author === 'auto' ? null : author },
    })).data!,
    onSuccess: (data) => { update(data); toast(t('digest.publishSent')); },
    onError: (e) => toast(t(e instanceof ApiError && e.status === 409 ? 'digest.publishConflict' : 'digest.error')),
  });
  const data = q.data;
  return (
    <Panel title={t('digest.title')} flow>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('digest.error')}</p>}
      {data && (
        <>
          <p>{t('digest.hint')}</p>
          <FormGrid aria-label={t('digest.test')} onSubmit={(event) => {
            event.preventDefault();
            if (!test.isPending) test.mutate();
          }} actions={<Button type="submit" variant="fill" loading={test.isPending}>{t('digest.test')}</Button>}>
            <Field label={t('digest.day')} type="date" value={day} onChange={(e) => setDay(e.target.value)} />
            <Select label={t('digest.author')} value={author} onValueChange={setAuthor}
              options={[{ value: 'auto', label: t('digest.auto') }, ...authors.map((name) => ({ value: name, label: name }))]} />
          </FormGrid>
          {data.test_state && <p role="status">{t('digest.last')} · {t(`digest.state.${data.test_state}`)}
            {data.test_seconds != null && <> · {t('digest.duration', { seconds: data.test_seconds })}</>}
          </p>}
          {data.test_state === 'tested' && <p>{t(data.test_generated ? 'digest.generated' : 'digest.template')}</p>}
          {data.preview && <p className={styles.preview}>{data.preview}</p>}
          <Cluster>
            <Switch aria-label={t('digest.daily')} checked={data.enabled} disabled={save.isPending} onCheckedChange={(enabled) => save.mutate(enabled)} />
            {t('digest.daily')}
          </Cluster>
          <p>{t('digest.schedule')}</p>
          <Cluster>
            <SureButton variant="outline" loading={publish.isPending} onConfirm={() => publish.mutate()}
              labels={[t('digest.publish'), t('digest.publishSure')]} />
          </Cluster>
          <p>{t('digest.publishHint')}</p>
          {data.daily_state && <p>{t('digest.today')} · {t(`digest.state.${data.daily_state}`)}</p>}
        </>
      )}
    </Panel>
  );
}
