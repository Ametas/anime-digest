import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, toast } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { useGrant } from './useUser';

/** Выдача Pro вручную: срок в днях и обязательная причина (уходит в аудит вместе с IP и номером запроса). */
export function GrantForm({ telegramId, onDone }: { telegramId: number; onDone?: () => void }) {
  const { t } = useTranslation('admin');
  const grant = useGrant(telegramId);
  const [days, setDays] = useState('30');
  const [reason, setReason] = useState('');
  const valid = Number(days) >= 1 && Number.isInteger(Number(days)) && reason.trim().length > 0;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    grant.mutate(
      { plan_code: 'pro', days: Number(days), reason: reason.trim() },
      { onSuccess: () => { setReason(''); toast.success(t('users.grant.done')); onDone?.(); }, onError: () => toast.error(t('users.grant.failed')) },
    );
  };

  return (
    <FormGrid onSubmit={submit} aria-label={t('users.grant.title')} actions={<Button type="submit" disabled={!valid} loading={grant.isPending}>{t('users.grant.submit')}</Button>}>
      <Field label={t('users.grant.days')} type="number" min={1} value={days} onChange={(e) => setDays(e.target.value)} />
      <Field label={t('users.grant.reason')} value={reason} onChange={(e) => setReason(e.target.value)} maxLength={200} required />
    </FormGrid>
  );
}
