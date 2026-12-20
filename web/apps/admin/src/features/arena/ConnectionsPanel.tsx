import type { components } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Panel, Select, SettingRow, SkeletonRows, toast } from '@anime-hub/ui';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { adminApi } from '../../api';
import { Cluster } from '../../shared/Cluster';
import styles from './Arena.module.css';

type Connection = components['schemas']['Connection'];
type Connections = components['schemas']['Connections'];
const path = '/v1/admin/arena/connections';
const key = ['admin', 'llm', 'connections'];
const protocols = ['openai', 'messages', 'messages_bearer', 'anthropic', 'gemini'];

export function useConnections() {
  return useQuery({ queryKey: key, queryFn: async () => (await adminApi.GET(path)).data! });
}

export function DigestChoice({ models }: { models: string[] }) {
  const { t } = useTranslation('admin');
  const qc = useQueryClient();
  const q = useConnections();
  const set = useMutation({
    mutationFn: async (value: string) => {
      const result = await adminApi.PUT('/v1/admin/arena/digest-model', { body: { model: value === '@auto' ? null : value } });
      if (!result.data) throw new Error();
      return result.data;
    },
    onSuccess: (data) => qc.setQueryData(key, data),
    onError: () => toast(t('arena.settings.failed')),
  });
  if (!q.data) return null;
  const selected = q.data.digest_model;
  const missing = selected && !models.includes(selected);
  return (
    <SettingRow title={t('llm.digest')} hint={t(missing ? 'llm.unavailable' : 'llm.digestHint')}>
      <Select label={t('llm.digest')} hideLabel disabled={set.isPending}
        options={[{ value: '@auto', label: t('llm.auto') }, ...(missing ? [selected] : []).concat(models).map((value) => ({ value, label: value }))]}
        value={selected ?? '@auto'} onValueChange={(v) => set.mutate(v)} />
    </SettingRow>
  );
}

function Editor({ current, items, close, saved }: {
  current?: Connection;
  items: Connection[];
  close: () => void;
  saved: (data: Connections) => void;
}) {
  const { t } = useTranslation('admin');
  const [protocol, setProtocol] = useState(current?.protocol ?? 'openai');
  const [endpoint, setEndpoint] = useState(current?.endpoint ?? '');
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const native = protocol === 'anthropic' || protocol === 'gemini';
  const needKey = !current || current.endpoint !== endpoint.trim() || protocol !== current.protocol;
  // Не передаём ключ в кеш мутаций, локальное хранилище или параметры URL.
  async function submit(form: FormData, remove = false) {
    if (busy) return;
    const value = (name: string) => String(form.get(name) ?? '').trim();
    const id = current?.id ?? (native ? protocol : value('id'));
    if (!current && items.some((item) => item.id === id)) {
      setError(t('llm.duplicate'));
      return;
    }
    setBusy(true);
    setError('');
    try {
      const result = await adminApi.PUT(path, { body: {
        id, protocol: remove ? current!.protocol : protocol, endpoint,
        models: value('models').split(/[,\n]/).map((m) => m.trim()).filter(Boolean),
        api_key: remove ? null : value('secret') || null, remove,
      } });
      if (!result.data) {
        setError(t(result.response.status === 409 ? 'llm.busy' : 'llm.invalid'));
        return;
      }
      saved(result.data);
    } catch {
      setError(t('llm.failed'));
    } finally {
      setBusy(false);
    }
  }
  if (confirm) return (
    <>
      <p>{t('llm.confirm', { name: current?.id })}</p>
      <Cluster>
        <Button variant="danger" loading={busy} onClick={() => void submit(new FormData(), true)}>{t('llm.remove')}</Button>
        <Button disabled={busy} onClick={() => setConfirm(false)}>{t('llm.cancel')}</Button>
      </Cluster>
      {error && <p role="alert">{error}</p>}
    </>
  );
  return (
    <FormGrid aria-label={t('llm.title')} onSubmit={(event) => {
      event.preventDefault();
      void submit(new FormData(event.currentTarget));
    }} actions={<Cluster>
      <Button type="submit" variant="fill" loading={busy}>{t('llm.save')}</Button>
      <Button disabled={busy} onClick={close}>{t('llm.cancel')}</Button>
      {current && <Button variant="linkDanger" disabled={busy} onClick={() => setConfirm(true)}>{t('llm.remove')}</Button>}
    </Cluster>}>
      <Select label={t('llm.protocol')} value={protocol} onValueChange={setProtocol}
        options={protocols.filter((v) => {
          if (!current) return true;
          if (['anthropic', 'gemini'].includes(current.id)) return v === current.protocol;
          return !['anthropic', 'gemini'].includes(v);
        }).map((value) => ({ value, label: t(`llm.formats.${value}`) }))} />
      <Field key={native ? protocol : 'custom'} label={t('llm.name')} name="id" required maxLength={64}
        defaultValue={current?.id ?? (native ? protocol : '')} readOnly={!!current || native} placeholder="deepseek-fast" />
      <Field type="url" label={t('llm.url')} required value={endpoint} onChange={(e) => setEndpoint(e.target.value)}
        placeholder={protocol === 'openai' ? 'https://api.example.com/v1' : 'https://api.example.com'} />
      <Field type="password" name="secret" label={t('llm.secret')} required={needKey} autoComplete="new-password"
        placeholder={needKey ? '' : t('llm.keep')} />
      <Field multiline rows={2} label={t('llm.models')} name="models" required defaultValue={current?.models.join('\n')} placeholder="deepseek-chat" />
      <p className={styles.hint}>{t('llm.hint')}</p>
      {error && <p role="alert">{error}</p>}
    </FormGrid>
  );
}

export function ConnectionsPanel() {
  const { t } = useTranslation('admin');
  const q = useConnections();
  const qc = useQueryClient();
  const [editing, setEditing] = useState<Connection | 'new' | null>(null);
  const close = () => setEditing(null);
  function saved(data: Connections) {
    qc.setQueryData(key, data);
    void qc.invalidateQueries({ queryKey: ['admin', 'arena'] });
    void qc.invalidateQueries({ queryKey: ['admin', 'tags'] });
    close();
    toast(t('llm.saved'));
  }
  return (
    <Panel title={t('llm.title')} flow>
      {q.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('arena.loadFailed')}</p>}
      {q.data && !q.data.writable && <p>{t('llm.master')}</p>}
      {!editing && q.data?.items.map((item) => (
        <SettingRow key={item.id} title={item.id} hint={[t(`llm.formats.${item.protocol}`), item.endpoint, item.models.join(', '), item.from_env ? t('llm.env') : ''].filter(Boolean).join(' · ')}>
          <Button size="sm" disabled={!q.data?.writable} onClick={() => setEditing(item)}>{t('llm.edit')}</Button>
        </SettingRow>
      ))}
      {editing && q.data ? <Editor current={editing === 'new' ? undefined : editing} items={q.data.items} close={close} saved={saved} />
        : <Button disabled={!q.data?.writable} onClick={() => setEditing('new')}>{t('llm.add')}</Button>}
    </Panel>
  );
}
