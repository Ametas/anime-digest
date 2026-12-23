import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel, SettingRow, SkeletonRows, toast } from '@anime-hub/ui';
import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { ConnectionForm } from './ConnectionForm';
import { type Connection, type Connections, connectionsKey, usageKey, useConnections } from './hooks';

/** Подключения моделей: список и форма. Ключ сюда не приходит, виден только его хвост. */
export function ConnectionsPanel() {
  const { t } = useTranslation('admin');
  const q = useConnections();
  const qc = useQueryClient();
  const [editing, setEditing] = useState<Connection | 'new' | null>(null);
  const close = () => setEditing(null);
  function saved(data: Connections) {
    qc.setQueryData(connectionsKey, data);
    void qc.invalidateQueries({ queryKey: ['admin', 'arena'] });
    void qc.invalidateQueries({ queryKey: ['admin', 'tags'] });
    void qc.invalidateQueries({ queryKey: ['admin', 'editorial'] });
    void qc.invalidateQueries({ queryKey: usageKey });
    close();
    toast.success(t('llm.saved'));
  }
  return (
    <Panel title={t('llm.title')} flow>
      {q.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('arena.loadFailed')}</p>}
      {q.data && !q.data.writable && <p>{t('llm.master')}</p>}
      {!editing && q.data?.items.map((item) => (
        <SettingRow key={item.id} title={item.id} hint={[t(`llm.formats.${item.protocol}`), item.endpoint, item.models.join(', '), item.key_tail ? t('llm.tail', { tail: item.key_tail }) : '', item.from_env ? t('llm.env') : ''].filter(Boolean).join(' · ')}>
          <Button size="sm" disabled={!q.data?.writable} onClick={() => setEditing(item)}>{t('llm.edit')}</Button>
        </SettingRow>
      ))}
      {editing && q.data ? <ConnectionForm current={editing === 'new' ? undefined : editing} items={q.data.items} close={close} saved={saved} />
        : <Button disabled={!q.data?.writable} onClick={() => setEditing('new')}>{t('llm.add')}</Button>}
    </Panel>
  );
}
