import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, SettingRow, Switch } from '@anime-hub/ui';
import type { ParamsDraft } from './params';
import { TitlePicker } from './TitlePicker';
import styles from './Awards.module.css';

/** Поля условия выбранного вида правила. */
export function KindParams({ kind, value, onChange }: { kind: string; value: ParamsDraft; onChange: (next: ParamsDraft) => void }) {
  const { t } = useTranslation('admin');
  if (kind === 'titles') {
    return (
      <div className={styles.params}>
        <ul className={styles.chosen}>
          {value.titles.map((title) => (
            <li key={title.id}>
              <Badge tone="lav">{title.name}</Badge>
              <Button size="sm" aria-label={t('awards.picker.remove', { name: title.name })} onClick={() => onChange({ ...value, titles: value.titles.filter((x) => x.id !== title.id) })}>×</Button>
            </li>
          ))}
        </ul>
        <TitlePicker
          actionLabel={t('awards.picker.add')}
          accept={(item) => item.shikimori_id != null && !value.titles.some((x) => x.id === item.shikimori_id)}
          onPick={(item) => onChange({ ...value, titles: [...value.titles, { id: item.shikimori_id!, name: item.name }] })}
        />
        <p className={styles.muted}>{t('awards.params.titlesHint')}</p>
      </div>
    );
  }
  if (kind === 'franchise_complete') {
    return (
      <div className={styles.params}>
        {value.franchise && <p><Badge tone="lav">{value.franchise.name}</Badge></p>}
        <TitlePicker
          actionLabel={t('awards.picker.choose')}
          accept={(item) => item.franchise_id != null}
          onPick={(item) => onChange({ ...value, franchise: { id: item.franchise_id!, name: item.name } })}
        />
        <SettingRow title={t('awards.params.all')} hint={t('awards.params.allHint')}>
          <Switch aria-label={t('awards.params.all')} checked={value.all} onCheckedChange={(all) => onChange({ ...value, all })} />
        </SettingRow>
      </div>
    );
  }
  if (kind === 'genre_completed') {
    return (
      <div className={styles.params}>
        <Field label={t('awards.params.genreId')} inputMode="numeric" value={value.genreId} onChange={(e) => onChange({ ...value, genreId: e.target.value })} />
        <Field label={t('awards.params.genreNames')} value={value.genreNames} onChange={(e) => onChange({ ...value, genreNames: e.target.value })} />
        <p className={styles.muted}>{t('awards.params.genreHint')}</p>
      </div>
    );
  }
  if (kind === 'dropped_early') {
    return (
      <div className={styles.params}>
        <Field label={t('awards.params.maxProgress')} inputMode="numeric" value={value.maxProgress} onChange={(e) => onChange({ ...value, maxProgress: e.target.value })} />
      </div>
    );
  }
  return <p className={styles.muted}>{t(`awards.params.none.${kind}`)}</p>;
}
