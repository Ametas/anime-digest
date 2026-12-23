import { useFormat, useTranslation } from '@anime-hub/i18n';
import { isPasskeySupported } from '@anime-hub/shell';
import { Badge, Button, DataTable, EmptyState, Field, FormGrid, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { useAddPasskey, usePasskeys, useRemovePasskey } from './usePasskeys';

/**
 * Passkey администратора: список ключей, добавление (имя + окно ключа в браузере) и удаление в два шага.
 * Passkey — второй способ открыть админку рядом с подтверждением входа на сайт, а не замок: наличие ключей первый способ не закрывает.
 */
export function PasskeysPanel() {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const list = usePasskeys();
  const add = useAddPasskey();
  const remove = useRemovePasskey();
  const [name, setName] = useState('');
  const [armed, setArmed] = useState<number | null>(null);
  const supported = isPasskeySupported();
  const keys = list.data ?? [];

  const submit = (e: FormEvent) => {
    e.preventDefault();
    add.mutate(name.trim(), {
      onSuccess: (done) => {
        if (done) { setName(''); toast.success(t('access.added')); }
      },
      onError: () => toast.error(t('access.addFailed')),
    });
  };

  const drop = (id: number) => {
    if (armed !== id) { setArmed(id); return; }
    remove.mutate(id, {
      onSuccess: () => { setArmed(null); toast.success(t('access.removed')); },
      onError: () => { setArmed(null); toast.error(t('access.removeFailed')); },
    });
  };

  return (
    <Panel title={t('access.title')} aside={<Badge tone={keys.length > 0 ? 'ok' : 'warn'}>{keys.length > 0 ? t('access.protected') : t('access.unprotected')}</Badge>} flow>
      <p>{keys.length > 0 ? t('access.hintKeys') : t('access.hintNoKeys')}</p>
      {list.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {list.isError && <p role="alert">{t('access.error')}</p>}
      {list.data && keys.length === 0 && <EmptyState title={t('access.empty')}>{t('access.emptyHint')}</EmptyState>}
      {keys.length > 0 && (
        <DataTable
          aria-label={t('access.list')}
          minWidth={520}
          columns={[
            { key: 'name', label: t('access.col.name') },
            { key: 'created', label: t('access.col.created') },
            { key: 'used', label: t('access.col.used') },
            { key: 'action', label: t('access.col.action') },
          ]}
          rows={keys.map((k) => ({
            key: String(k.id),
            cells: [
              k.name,
              dateTime(k.created_at),
              k.last_used_at ? dateTime(k.last_used_at) : t('access.neverUsed'),
              <Button key="d" size="sm" variant="danger" loading={remove.isPending && armed === k.id} onClick={() => drop(k.id)}>
                {armed === k.id ? t('access.confirmRemove') : t('access.remove')}
              </Button>,
            ],
          }))}
        />
      )}
      {supported ? (
        <FormGrid onSubmit={submit} aria-label={t('access.addTitle')} actions={<Button type="submit" variant="fill" disabled={name.trim() === ''} loading={add.isPending}>{t('access.add')}</Button>}>
          <Field label={t('access.name')} value={name} onChange={(e) => setName(e.target.value)} maxLength={64} required placeholder={t('access.namePlaceholder')} />
        </FormGrid>
      ) : (
        <p role="alert">{t('access.unsupported')}</p>
      )}
    </Panel>
  );
}
