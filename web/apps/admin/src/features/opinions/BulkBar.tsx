import { useTranslation } from '@anime-hub/i18n';
import { Button, Select } from '@anime-hub/ui';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { SaveBar } from '../../shared/SaveBar';
import { SureButton } from '../../shared/SureButton';
import { type Action, type Filter, type Item, type Mascot, useBulk } from './hooks';
import styles from './Opinions.module.css';

const MASCOTS: readonly Mascot[] = ['aya', 'rei', 'yuki', 'kai'];

/** Что сделать со всеми выбранными текстами. Полоса держится внизу экрана, пока выбран хотя бы один. */
export function BulkBar({ items, filter, onDone }: { items: readonly Item[]; filter: Filter; onDone: () => void }) {
  const { t } = useTranslation(['admin', 'common']);
  const [mascot, setMascot] = useState<Mascot | ''>('');
  const bulk = useBulk();
  const count = items.length;
  const error = bulk.error as AdminError | null;
  const run = (action: Action) => bulk.mutate(
    { action, items: items.map(({ title_id, lang }) => ({ title_id, lang })), ...(action === 'voice' && mascot ? { mascot } : {}) },
    { onSuccess: () => { setMascot(''); onDone(); } },
  );
  const name = (m: Mascot) => t(`common:mascots.${m}.name`);
  const plain = { size: 'sm', variant: 'ghost', loading: bulk.isPending } as const;
  return (
    <SaveBar open={count > 0} warning={error && t('opinions.review.saveError', { detail: error.message })}>
      <strong role="status">{t('opinions.bulk.selected', { count })}</strong>
      {filter !== 'approved' && <Button {...plain} variant="outline" onClick={() => run('publish')}>{t('opinions.review.approve')}</Button>}
      {filter === 'approved' && <Button {...plain} variant="outline" onClick={() => run('hide')}>{t('opinions.review.hide')}</Button>}
      {filter !== 'rejected' && <Button {...plain} onClick={() => run('rewrite')}>{t('opinions.review.reject')}</Button>}
      <SureButton {...plain} labels={[t('opinions.bulk.delete'), t('opinions.bulk.deleteSure', { count })]} onConfirm={() => run('delete')} />
      <Select className={styles.voice} hideLabel label={t('opinions.bulk.voice')} value={mascot} onValueChange={(v) => setMascot(v as Mascot | '')}
        options={[{ value: '', label: t('opinions.bulk.voice') }, ...MASCOTS.map((m) => ({ value: m, label: name(m) }))]} />
      {mascot && <SureButton {...plain} labels={[t('opinions.bulk.give', { name: name(mascot) }), t('opinions.bulk.giveSure')]} onConfirm={() => run('voice')} />}
      <Button {...plain} loading={false} onClick={onDone}>{t('opinions.bulk.clear')}</Button>
    </SaveBar>
  );
}
