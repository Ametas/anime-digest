import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Medallion, Panel, Sheet, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { useFrames, useRules, type Rule } from './hooks';
import { RuleEditor } from './RuleEditor';
import styles from './Awards.module.css';

/** Конструктор секретных наград: список правил и шторка с редактором. Правило нельзя удалить, его выключают (выданное остаётся). */
export function AwardsScreen() {
  const { t } = useTranslation('admin');
  const rules = useRules();
  const frames = useFrames();
  const [editing, setEditing] = useState<Rule | 'new' | null>(null);
  const close = () => setEditing(null);
  return (
    <Panel title={t('awards.title.screen')} aside={<Button variant="fill" size="sm" onClick={() => setEditing('new')}>{t('awards.new')}</Button>} flow>
      <p className={styles.muted}>{t('awards.intro')}</p>
      {rules.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {rules.isError && <p role="alert">{t('awards.loadError')}</p>}
      {rules.data?.length === 0 && <EmptyState title={t('awards.empty')} />}
      <ul className={styles.rows}>
        {rules.data?.map((r) => (
          <li key={r.code} className={styles.row}>
            <span className={styles.medal}>
              <Medallion artwork={r.artwork} artworkUrl={r.artwork_url ? `${r.artwork_url}?size=128` : null} tone={r.rarity as never} label={t(`common:awards.rarity.${r.rarity}`)} compact />
            </span>
            <span className={styles.rowText}>
              <Button variant="row" onClick={() => setEditing(r)}>{r.title}</Button>
              <span className={styles.muted}>{r.condition}</span>
              <span className={styles.meta}>
                <Badge>{t(`awards.kind.${r.kind}`)}</Badge>
                <Badge tone="lav">{t(`common:awards.rarity.${r.rarity}`)}</Badge>
                {!r.enabled && <Badge tone="off">{t('awards.off')}</Badge>}
              </span>
            </span>
            <span className={styles.muted}>{r.code}</span>
          </li>
        ))}
      </ul>
      <Sheet open={editing !== null} onOpenChange={(open) => { if (!open) close(); }} title={editing === 'new' ? t('awards.new') : (editing?.title ?? '')} closeLabel={t('awards.close')}>
        {editing !== null && frames.data && <RuleEditor key={editing === 'new' ? 'new' : editing.code} rule={editing === 'new' ? null : editing} frames={frames.data} onDone={close} />}
      </Sheet>
    </Panel>
  );
}
