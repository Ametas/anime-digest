import { useTranslation } from '@anime-hub/i18n';
import { SkeletonRows } from '@anime-hub/ui';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import { PostsPanel } from './PostsPanel';
import { useEditorial } from './useEditorial';

/** Раздел «Редакция»: настройки и запуск сборки выпусков «Теперь можно смотреть залпом» и история версий. Утренний дайджест живёт отдельно в «База и система». */
export function EditorialScreen() {
  const { t } = useTranslation('admin');
  const q = useEditorial();
  if (q.isPending) return <SkeletonRows rows={5} aria-label={t('common.loading')} />;
  if (!q.data) return <p role="alert">{t('editorial.error')}</p>;
  return (
    <>
      <SettingsPanel data={q.data} />
      <GeneratePanel />
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      <PostsPanel posts={q.data.posts} />
    </>
  );
}
