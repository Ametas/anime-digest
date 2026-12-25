import { useTranslation } from '@anime-hub/i18n';

/** Докуда дошёл друг: серия, а у манги глава и, если отмечены, тома (тома API отдаёт только у манги). */
export function FriendProgress({ of, className }: { of: { progress: number; progress_volumes?: number | null }; className?: string }) {
  const { t } = useTranslation('site');
  const context = of.progress_volumes == null ? undefined : 'manga';
  return (
    <span className={className}>
      {t('friends.ofTitle.episode', { count: of.progress, context })}
      {of.progress_volumes ? ` · ${t('friends.ofTitle.volumes', { count: of.progress_volumes })}` : null}
    </span>
  );
}
