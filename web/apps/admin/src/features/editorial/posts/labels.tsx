import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import { rubricLabel } from '../rubrics';
import { states } from '../states';
import type { EditorialPost } from '../useEditorial';

/** Номера дайджеста и рубрик независимы, поэтому одного id мало. */
export const postKey = (p: EditorialPost) => `${p.rubric ?? 'digest'}-${p.id}-${p.revision}`;

/** Адрес выпуска в админке: ссылка открывает его карточку. */
export const postPath = (p: EditorialPost) =>
  `/channel/posts?${new URLSearchParams({ ...(p.rubric?.startsWith('manga_') ? { ch: 'manga' } : {}), post: postKey(p) })}`;

export function usePostLabels() {
  const { t } = useTranslation('admin');
  return {
    rubric: (p: EditorialPost) => rubricLabel(t, p.rubric),
    state: (p: EditorialPost) => {
      if (p.deleted) return t('editorial.remove.gone');
      if (p.removal === 'asked') return t('editorial.remove.asked');
      if (p.reason === 'withdrawn') return t('editorial.withdraw.state');
      if (p.state === 'preparing' && p.model) return t('editorial.posts.writing', { n: p.elapsed ?? 0 });
      return t(`editorial.state.${p.state}`);
    },
  };
}

/** Чей текст: название модели, пока она пишет и когда написала; «шаблон», если модели нет или она не ответила. */
export function Writer({ post }: { post: EditorialPost }) {
  const { t } = useTranslation('admin');
  const pending = post.state === 'queued' || post.state === 'preparing';
  if (post.model && (post.generated || pending)) return <Badge tone={post.generated ? 'ok' : 'neutral'}>{post.model}</Badge>;
  if (pending) return <Badge tone="off">{t('editorial.kind.template')}</Badge>;
  return <Badge tone={post.generated ? 'ok' : 'off'}>{t(post.generated ? 'editorial.kind.generated' : post.model ? 'editorial.kind.silent' : 'editorial.kind.template')}</Badge>;
}

export const toneOf = (p: EditorialPost) => (p.deleted || p.removal === 'asked' ? 'off' : states[p.state]?.tone);
