import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, FormGrid, Panel, toast } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { useBlock } from './useUser';

interface Props {
  telegramId: number;
  blocked: boolean;
  reason?: string | null;
  since?: string | null;
  onDone?: () => void;
}

/** Блокировка и разблокировка с обязательной причиной (уходит в аудит). Блокировка в два шага: заблокированный не пользуется ни ботами, ни сайтом. */
export function BlockPanel({ telegramId, blocked, reason, since, onDone }: Props) {
  const { t } = useTranslation('admin');
  const { date } = useFormat();
  const mutate = useBlock(telegramId);
  const [text, setText] = useState('');
  const [armed, setArmed] = useState(false);
  const clean = text.trim();

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!blocked && !armed) { setArmed(true); return; }
    mutate.mutate(
      { block: !blocked, reason: clean },
      {
        onSuccess: () => { setText(''); setArmed(false); toast.success(t(blocked ? 'users.block.unblocked' : 'users.block.blocked')); onDone?.(); },
        onError: () => { setArmed(false); toast.error(t('users.block.failed')); },
      },
    );
  };

  return (
    <Panel title={t('users.block.title')} aside={blocked ? <Badge tone="bad">{t('users.status.blocked')}</Badge> : undefined} flow>
      {blocked ? (
        <p>{t('users.block.since', { date: since ? date(since) : '—', reason: reason ?? '—' })}</p>
      ) : (
        <p>{t('users.block.hint')}</p>
      )}
      <FormGrid
        onSubmit={submit}
        aria-label={t('users.block.title')}
        actions={
          <Button type="submit" variant={blocked ? 'fill' : 'danger'} disabled={clean === ''} loading={mutate.isPending}>
            {blocked ? t('users.block.unblock') : armed ? t('users.block.confirm') : t('users.block.block')}
          </Button>
        }
      >
        <Field label={t('users.block.reason')} value={text} onChange={(e) => { setText(e.target.value); setArmed(false); }} maxLength={200} required />
      </FormGrid>
    </Panel>
  );
}
