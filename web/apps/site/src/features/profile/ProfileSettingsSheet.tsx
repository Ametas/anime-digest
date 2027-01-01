import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow, Sheet, SkeletonSettings, Switch } from '@anime-hub/ui';
import { type ProfileBlock, useProfileSettings, useSaveProfileSettings } from './hooks';
import styles from './Profile.module.css';

/** Блоки в порядке на экране; для каждого — подсказка, с какого уровня доступа друзей он вообще виден. */
export const BLOCKS = ['stats', 'watching', 'genres', 'favorites', 'activity', 'achievements', 'mutual'] as const satisfies readonly ProfileBlock[];

/** Шторка «Что видят друзья»: выключатели блоков профиля. Уровень доступа (кто и что видит) задаётся на экране друзей, здесь — только состав профиля. */
export function ProfileSettingsSheet({ open, onOpenChange, onPreview }: { /** Показать профиль глазами друга; есть только на экране профиля. */ onPreview?: () => void; open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation('site');
  const settings = useProfileSettings();
  const save = useSaveProfileSettings();
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t('profile.settings.title')} description={t('profile.settings.hint')} closeLabel={t('profile.settings.close')} size="narrow">
      {settings.isPending && <SkeletonSettings rows={6} aria-label={t('profile.loading')} />}
      {settings.isError && <p role="alert">{t('profile.error')}</p>}
      {settings.data && BLOCKS.map((b) => (
        <SettingRow key={b} title={t(`profile.settings.${b}`)} hint={t(`profile.settings.${b}Hint`)}>
          <Switch aria-label={t(`profile.settings.${b}`)} checked={settings.data[`show_${b}`]} disabled={save.isPending}
            onCheckedChange={(v) => save.mutate({ [`show_${b}`]: v })} />
        </SettingRow>
      ))}
      {settings.data && onPreview && <Button disabled={save.isPending} onClick={onPreview}>{t('profile.preview')}</Button>}
      {save.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </Sheet>
  );
}
