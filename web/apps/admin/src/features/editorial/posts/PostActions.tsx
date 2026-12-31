import { useTranslation } from '@anime-hub/i18n';
import { toast } from '@anime-hub/ui';
import { SureButton } from '../../../shared/SureButton';
import { type EditorialPost, type Rubric, useEditorialBusy, usePublish, useRemove, useWithdraw } from '../useEditorial';

/** Действия с версией: «Опубликовать», пока она ждёт решения, «Убрать» из очереди и «Удалить» вышедший пост. Тест убирается сразу, остальное — вторым нажатием. */
export function PostActions({ post, rubric = 'binge', full = false }: { post: EditorialPost; /** У дайджеста её нет: удаление идёт по номеру сообщения, а рубрика нужна только для ответа ручки. */ rubric?: Rubric; /** Открытая карточка: показать и «Опубликовать» с «Удалить», в строке таблицы только «Убрать». */ full?: boolean }) {
  const { t } = useTranslation('admin');
  const withdraw = useWithdraw(rubric);
  const release = usePublish(rubric);
  const remove = useRemove(rubric);
  const busy = useEditorialBusy();
  const name = { rev: post.revision, day: post.day };
  const button = (kind: 'withdraw' | 'publish' | 'remove', pending: boolean, run: (done: { onSuccess: () => void; onError: () => void }) => void, skip = false) => (
    <SureButton size="sm" loading={pending} disabled={busy && !pending} skip={skip}
      labels={[t(`editorial.${kind}.button`), t(`editorial.${kind}.sure`)]}
      names={[t(`editorial.${kind}.label`, name), t(`editorial.${kind}.sureLabel`, name)]}
      onConfirm={() => run({
        onSuccess: () => toast.success(t(`editorial.${kind}.done`)),
        onError: () => toast.error(t(`editorial.${kind}.failed`)),
      })} />
  );
  return (
    <>
      {full && post.publishable && button('publish', release.isPending, (done) => release.mutate(post, done))}
      {post.removable && button('withdraw', withdraw.isPending, (done) => withdraw.mutate(post, done), post.test)}
      {full && post.deletable && post.message_id != null && button('remove', remove.isPending, (done) => remove.mutate(post.message_id!, done))}
    </>
  );
}
