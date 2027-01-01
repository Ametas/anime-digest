import { LANGUAGES, type Language, pickLanguage, useTranslation } from '@anime-hub/i18n';
import { Segmented, Select, SettingGroup, SettingRow } from '@anime-hub/ui';
import { useMemo } from 'react';
import { useProfile } from '../session';
import { type Dubs, usePatchContent, usePatchTimezone } from './hooks';

/** Часовые пояса браузера (IANA); если браузер список не отдаёт, остаётся один текущий пояс. */
function zones(current: string): string[] {
  const all = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : [];
  return all.includes(current) ? all : [current, ...all];
}

const DUBS = ['auto', 'ru', 'none'] as const satisfies readonly Dubs[];

/** Язык сайта: на нём и тексты, и каталог. Названия языков — на них самих. */
function LanguageGroup({ value }: { value: Language }) {
  const { t } = useTranslation('site');
  const patch = usePatchContent();
  // пока ответ не пришёл, показываем выбранное
  const shown = patch.isPending && patch.variables && 'language' in patch.variables ? patch.variables.language : value;
  return (
    <SettingGroup bare title={t('settings.language.title')} note={t('settings.language.hint')} error={patch.isError && t('settings.saveError')}>
      <Segmented variant="pills" aria-label={t('settings.language.title')} value={shown} options={LANGUAGES.map((v) => ({ value: v, label: t(`settings.language.${v}`) }))} onValueChange={(language) => { if (!patch.isPending) patch.mutate({ language }); }} />
    </SettingGroup>
  );
}

/** Предлагать ли русскую озвучку: выбор отдельный от языка сайта. */
function DubsGroup({ value }: { value: Dubs }) {
  const { t } = useTranslation('site');
  const patch = usePatchContent();
  return (
    <SettingGroup title={t('settings.dubs.group')} error={patch.isError && t('settings.saveError')}>
      <SettingRow title={t('settings.dubs.title')} hint={t('settings.dubs.hint')}>
        <Select label={t('settings.dubs.title')} hideLabel value={value} options={DUBS.map((v) => ({ value: v, label: t(`settings.dubs.${v}`) }))} disabled={patch.isPending} onValueChange={(v) => patch.mutate({ dubs: v as Dubs })} />
      </SettingRow>
    </SettingGroup>
  );
}

/** Часовой пояс: по нему считаются время дайджеста, тихие часы, расписание выхода серий и «сегодня». Проверяет и сохраняет API. */
function ZoneGroup({ value }: { value: string }) {
  const { t } = useTranslation('site');
  const patch = usePatchTimezone();
  const options = useMemo(() => zones(value).map((z) => ({ value: z, label: z })), [value]);
  return (
    <SettingGroup title={t('settings.timezone.group')} error={patch.isError && t('settings.saveError')}>
      <SettingRow title={t('settings.timezone.title')} hint={t('settings.timezone.hint')}>
        <Select label={t('settings.timezone.title')} hideLabel value={value} options={options} disabled={patch.isPending} onValueChange={(v) => patch.mutate(v)} />
      </SettingRow>
    </SettingGroup>
  );
}

/** Язык и время: язык сайта, русская озвучка, часовой пояс. */
export function LocalePanel() {
  const profile = useProfile().data;
  if (!profile) return null;
  return (
    <>
      <LanguageGroup value={pickLanguage(profile.language)} />
      <DubsGroup value={profile.dubs ?? 'auto'} />
      <ZoneGroup value={profile.timezone} />
    </>
  );
}
