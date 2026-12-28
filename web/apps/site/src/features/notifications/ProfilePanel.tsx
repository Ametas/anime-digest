import { useTranslation } from '@anime-hub/i18n';
import { Select, SettingRow } from '@anime-hub/ui';
import { useMemo } from 'react';
import { useProfile } from '../session';
import { type Dubs, usePatchDubs, usePatchTimezone } from './hooks';
import styles from './Notifications.module.css';

/** Часовые пояса браузера (IANA); если браузер список не отдаёт, остаётся один текущий пояс. */
function zones(current: string): string[] {
  const all = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : [];
  return all.includes(current) ? all : [current, ...all];
}

const DUBS = ['auto', 'ru', 'none'] as const satisfies readonly Dubs[];

/** Предлагать ли русскую озвучку: выбор отдельный от языка сайта. */
function DubsRow({ value }: { value: Dubs }) {
  const { t } = useTranslation('site');
  const patch = usePatchDubs();
  return (
    <SettingRow title={t('settings.dubs.title')} hint={t('settings.dubs.hint')}>
      <Select label={t('settings.dubs.title')} hideLabel value={value} options={DUBS.map((v) => ({ value: v, label: t(`settings.dubs.${v}`) }))} disabled={patch.isPending} onValueChange={(v) => patch.mutate(v as Dubs)} />
      {patch.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </SettingRow>
  );
}

/** Настройки профиля. Часовой пояс: по нему считаются время дайджеста, тихие часы, расписание выхода серий и «сегодня». Проверяет и сохраняет API. */
export function ProfilePanel() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const patch = usePatchTimezone();
  const tz = profile.data?.timezone;
  const options = useMemo(() => (tz ? zones(tz).map((z) => ({ value: z, label: z })) : []), [tz]);
  if (!tz) return null;
  return (
    <>
      <SettingRow title={t('settings.timezone.title')} hint={t('settings.timezone.hint')}>
        <Select label={t('settings.timezone.title')} hideLabel value={tz} options={options} disabled={patch.isPending} onValueChange={(v) => patch.mutate(v)} />
        {patch.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
      </SettingRow>
      <DubsRow value={profile.data?.dubs ?? 'auto'} />
    </>
  );
}
