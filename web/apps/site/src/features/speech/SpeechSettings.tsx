import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards, Progress, SettingGroup, SettingRow, Switch } from '@anime-hub/ui';
import { fileSize } from './modelStore';
import manifest from './package-manifest.json';
import { useMode } from './preference';
import styles from './Speech.module.css';
import { useDeviceAllowed } from './useDeviceAllowed';
import { usePackage } from './usePackage';

type Package = ReturnType<typeof usePackage>;

/** Модель в этом браузере: что установлено, загрузка с ходом, удаление. */
function ModelRow({ pack, allowed }: { pack: Package; allowed: boolean }) {
  const { t, i18n } = useTranslation('site');
  const { current, info, ready, operation, percent, manage, cancel } = pack;
  const busy = Boolean(operation);
  const size = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(fileSize / 1048576);
  const action = ready ? 'reinstall' : info.data ? 'update' : 'install';
  const state = info.isPending ? 'checking' : ready ? 'installed' : allowed ? 'missing' : 'absent';
  return (
    <SettingRow
      title={<span role="status">{t('speech.local.' + state)}</span>}
      hint={<>{t('speech.local.package', { size, version: manifest.version })}{operation === 'install' && <Progress className={styles.bar} value={percent} aria-label={t('speech.local.install')} />}</>}
    >
      {operation === 'install'
        ? <Button size="sm" onClick={cancel}>{t('speech.cancel')}</Button>
        : allowed && current !== 'server' && <Button size="sm" variant={ready ? 'outline' : 'fill'} disabled={busy || info.isPending || info.isError} onClick={() => void manage(false)}>{t('speech.local.' + action)}</Button>}
      {info.data && <Button size="sm" variant="danger" disabled={busy} onClick={() => void manage(true)}>{t('speech.local.remove')}</Button>}
    </SettingRow>
  );
}

/** Распознавание речи: где обрабатывается запись и модель для работы на устройстве. */
export function SpeechSettings() {
  const { t } = useTranslation('site');
  const allowed = useDeviceAllowed();
  const pack = usePackage();
  const { current, supported, info, ready, operation, problem, choose } = pack;
  const local = current !== 'server';
  const busy = Boolean(operation);
  // Выключено в админке: раздел нужен только тем, кому есть что вернуть или удалить.
  if (!allowed && !local && !info.data) return null;
  const places = allowed || local ? (['server', 'device'] as const) : (['server'] as const);
  return (
    <SettingGroup
      title={t('speech.local.title')}
      error={problem || (info.isError && t('speech.local.storage'))}
      note={allowed ? local && t('speech.local.hint') : t('speech.local.disabled')}
    >
      <ChoiceCards layout="list" aria-label={t('speech.local.title')} disabled={busy} value={local ? 'device' : 'server'} onValueChange={choose}
        options={places.map((v) => ({ value: v, label: t(`speech.local.${v}`), hint: t(`speech.local.${v}Hint`) }))} />
      {allowed && local && !supported && <SettingRow role="status" title={t('speech.local.unsupported')} />}
      {supported && (local || info.data) && <ModelRow pack={pack} allowed={allowed} />}
      {supported && allowed && local && ready && (
        <SettingRow title={t('speech.local.warm')} hint={t('speech.local.warmHint')}>
          <Switch aria-label={t('speech.local.warm')} checked={current === 'warm'} disabled={busy} onCheckedChange={(on) => choose(on ? 'warm' : 'device')} />
        </SettingRow>
      )}
    </SettingGroup>
  );
}

/** Коротко для списка разделов: кто распознаёт речь. */
export function SpeechSummary() {
  const { t } = useTranslation('site');
  return t(useMode() === 'server' ? 'settings.summary.speechServer' : 'settings.summary.speechDevice');
}
