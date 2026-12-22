import { useTranslation } from '@anime-hub/i18n';
import { toast } from '@anime-hub/ui';
import { SureButton } from '../../shared/SureButton';
import { type EditorialPost, type Rubric, useEditorialBusy, usePublish, useWithdraw } from './useEditorial';

/** Действия с версией: «Опубликовать», пока она ждёт решения, и «Убрать» из очереди. Тест убирается сразу, остальное — вторым нажатием. */
export function PostActions({ post, rubric, publish = false }: { post: EditorialPost; rubric: Rubric; /** Показать и «Опубликовать». */ publish?: boolean }) {
  const { t } = useTranslation('admin');
  const withdraw = useWithdraw(rubric);
  const release = usePublish(rubric);
  const busy = useEditorialBusy();
  const name = { rev: post.revision, day: post.day };
  const button = (kind: 'withdraw' | 'publish', run: typeof withdraw, skip = false) => (
    <SureButton size="sm" loading={run.isPending} disabled={busy && !run.isPending} skip={skip}
      labels={[t(`editorial.${kind}.button`), t(`editorial.${kind}.sure`)]}
      names={[t(`editorial.${kind}.label`, name), t(`editorial.${kind}.sureLabel`, name)]}
      onConfirm={() => run.mutate(post, {
        onSuccess: () => toast(t(`editorial.${kind}.done`)),
        onError: () => toast(t(`editorial.${kind}.failed`)),
      })} />
  );
  return (
    <>
      {publish && post.publishable && button('publish', release)}
      {post.removable && button('withdraw', withdraw, post.test)}
    </>
  );
}
