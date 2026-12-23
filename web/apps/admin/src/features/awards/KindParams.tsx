import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Select, SettingRow, Switch } from '@anime-hub/ui';
import { MASCOTS, type ParamsDraft } from './params';
import { TitlePicker } from './TitlePicker';
import styles from './Awards.module.css';

/** «Каждый из четырёх» в списке маскотов. */
const EVERYONE = 'everyone';

/** Поля условия выбранного вида правила. */
export function KindParams({ kind, value, onChange }: { kind: string; value: ParamsDraft; onChange: (next: ParamsDraft) => void }) {
  const { t } = useTranslation('admin');
  if (kind === 'titles') {
    return (
      <div className={styles.params}>
        {value.titles.length === 0 ? <p className={styles.muted}>{t('awards.params.noTitles')}</p> : (
          <ul className={styles.chosen} aria-label={t('awards.params.chosen')}>
            {value.titles.map((title) => (
              <li key={title.id} className={styles.pick}>
                <span className={styles.hitText}>
                  <b>{title.name ?? t('awards.params.unknownTitle')}</b>
                  <span className={styles.muted}>{t('awards.params.shikimoriId', { id: title.id })}</span>
                </span>
                <Button size="sm" aria-label={t('awards.picker.remove', { name: title.name ?? title.id })} onClick={() => onChange({ ...value, titles: value.titles.filter((x) => x.id !== title.id) })}>{t('awards.picker.removeShort')}</Button>
              </li>
            ))}
          </ul>
        )}
        <TitlePicker
          actionLabel={t('awards.picker.add')}
          blocked={(item) => (item.shikimori_id == null ? 'noShikimori' : value.titles.some((x) => x.id === item.shikimori_id) ? 'added' : null)}
          onPick={(item) => onChange({ ...value, titles: [...value.titles, { id: item.shikimori_id!, name: item.name }] })}
        />
        <p className={styles.muted}>{t('awards.params.titlesHint')}</p>
      </div>
    );
  }
  if (kind === 'franchise_complete') {
    return (
      <div className={styles.params}>
        {value.franchise && <p className={styles.pick}><span className={styles.hitText}><b>{value.franchise.name}</b><span className={styles.muted}>{t('awards.params.franchiseId', { id: value.franchise.id })}</span></span></p>}
        <TitlePicker
          actionLabel={t('awards.picker.choose')}
          blocked={(item) => (item.franchise_id == null ? 'noFranchise' : null)}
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
  if (kind === 'awards') {
    return (
      <div className={styles.params}>
        <Field label={t('awards.params.codes')} value={value.codes} placeholder="favorite_aya_3, favorite_kai_3" onChange={(e) => onChange({ ...value, codes: e.target.value })} />
        <p className={styles.muted}>{t('awards.params.codesHint')}</p>
      </div>
    );
  }
  if (kind === 'mascot_favorite') {
    return (
      <div className={styles.params}>
        <Select
          label={t('awards.params.mascot')}
          value={value.mascot || EVERYONE}
          options={[...MASCOTS.map((m) => ({ value: m as string, label: t(`mascots.${m}.name`, { ns: 'common' }) })), { value: EVERYONE, label: t('awards.params.everyone') }]}
          onValueChange={(mascot) => onChange({ ...value, mascot: mascot === EVERYONE ? '' : mascot })}
        />
        <p className={styles.muted}>{t('awards.params.mascotHint')}</p>
      </div>
    );
  }
  return <p className={styles.muted}>{t(`awards.params.none.${kind}`)}</p>;
}
