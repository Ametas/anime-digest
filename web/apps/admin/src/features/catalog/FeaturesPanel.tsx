import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Panel, SettingRow, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { useFeatures, useSwitchFeature } from './hooks';

/** Администратор может вернуть функцию к исходному значению, заданному в API или в .env. */
export function FeaturesPanel() {
  const { t } = useTranslation('admin');
  const q = useFeatures();
  const change = useSwitchFeature();
  const apply = (key: string, enabled: boolean | null) => change.mutate({ key, enabled }, { onError: () => toast.error(t('catalog.features.failed')) });
  return (
    <Panel title={t('catalog.features.title')}>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data?.items.map((f) => (
        <SettingRow
          key={f.key}
          title={t(`catalog.features.items.${f.key}.title`, { defaultValue: f.key })}
          hint={t(`catalog.features.items.${f.key}.hint`, { defaultValue: '' })}
          badge={f.enabled !== f.default_enabled ? <Badge tone="warn">{t([`catalog.features.items.${f.key}.overridden`, 'catalog.features.overridden'], { state: f.default_enabled ? t('catalog.providers.on') : t('catalog.providers.off') })}</Badge> : undefined}
        >
          <Switch aria-label={t(`catalog.features.items.${f.key}.title`, { defaultValue: f.key })} checked={f.enabled} disabled={change.isPending} onCheckedChange={(on) => apply(f.key, on)} />
          {f.enabled !== f.default_enabled && <Button size="sm" variant="ghost" disabled={change.isPending} onClick={() => apply(f.key, null)}>{t([`catalog.features.items.${f.key}.reset`, 'catalog.providers.reset'])}</Button>}
        </SettingRow>
      ))}
    </Panel>
  );
}
