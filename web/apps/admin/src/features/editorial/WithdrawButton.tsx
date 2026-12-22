import { useTranslation } from '@anime-hub/i18n';
import { Button, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { type EditorialPost, type Rubric, useEditorialBusy, useWithdraw } from './useEditorial';

/** «Убрать» для версии в очереди. Тест убирается сразу, у настоящего выпуска нужен второй клик: одобрение уже не вернуть. */
export function WithdrawButton({ post, rubric }: { post: EditorialPost; rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const withdraw = useWithdraw(rubric);
  const busy = useEditorialBusy();
  const [sure, setSure] = useState(false);
  const name = { rev: post.revision, day: post.day };
  if (!post.removable) return null;
  function click() {
    if (!post.test && !sure) return setSure(true);
    withdraw.mutate(post, {
      onSuccess: () => toast(t('editorial.withdraw.done')),
      onError: () => toast(t('editorial.withdraw.failed')),
    });
  }
  return (
    <Button size="sm" variant={sure ? 'danger' : undefined} loading={withdraw.isPending} disabled={busy && !withdraw.isPending}
      aria-label={t(sure ? 'editorial.withdraw.sureLabel' : 'editorial.withdraw.label', name)} onClick={click} onBlur={() => setSure(false)}>
      {t(sure ? 'editorial.withdraw.sure' : 'editorial.withdraw.button')}
    </Button>
  );
}
