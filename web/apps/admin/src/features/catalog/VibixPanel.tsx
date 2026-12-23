import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Panel, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { Cluster } from '../../shared/Cluster';
import { useSaveVibixSettings, useVibixSettings } from './hooks';

export function VibixPanel() {
  const { t } = useTranslation('admin');
  const q = useVibixSettings();
  const save = useSaveVibixSettings();
  const [draft, setDraft] = useState<{ enabled: boolean; size: string; seconds: string }>();
  const data = q.data;
  const form = draft ?? (data && { enabled: data.enabled, size: String(data.page_size), seconds: String(data.interval_secs) });
  const changed = data && form && (form.enabled !== data.enabled || Number(form.size) !== data.page_size || Number(form.seconds) !== data.interval_secs);

  return (
    <Panel title={t('catalog.vibix.title')} flow>
      {q.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {form && (
        <FormGrid
          aria-label={t('catalog.vibix.title')}
          onSubmit={(event) => {
            event.preventDefault();
            if (!changed || save.isPending) return;
            save.mutate({ enabled: form.enabled, page_size: Number(form.size), interval_secs: Number(form.seconds) }, {
              onSuccess: () => { setDraft(undefined); toast.success(t('catalog.vibix.saved')); },
              onError: () => toast.error(t('catalog.vibix.failed')),
            });
          }}
          actions={
            <>
              <Button type="submit" variant="fill" disabled={!changed} loading={save.isPending}>{t('catalog.vibix.save')}</Button>
              {data && Number(form.size) !== data.page_size && <span>{t('catalog.vibix.restart')}</span>}
            </>
          }
        >
          <Cluster>
            <Switch aria-label={t('catalog.vibix.enabled')} checked={form.enabled} disabled={save.isPending}
              onCheckedChange={(enabled) => setDraft({ ...form, enabled })} />
            {t('catalog.vibix.enabled')}
          </Cluster>
          <Field label={t('catalog.vibix.size')} type="number" min={1} max={100} required disabled={save.isPending}
            value={form.size} onChange={(e) => setDraft({ ...form, size: e.target.value })} />
          <Field label={t('catalog.vibix.interval')} type="number" min={30} max={86400} required disabled={save.isPending}
            value={form.seconds} onChange={(e) => setDraft({ ...form, seconds: e.target.value })} />
        </FormGrid>
      )}
      <p>{t('catalog.vibix.hint')}</p>
    </Panel>
  );
}
