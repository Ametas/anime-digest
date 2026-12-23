import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, ExternalLink, Panel, SkeletonRows, toast } from '@anime-hub/ui';
import { Cluster } from '../../shared/Cluster';
import { useIgnoreQuarantine, useQuarantine } from './hooks';
import styles from './Quarantine.module.css';

const KIND_TONE = { unknown_entity: 'neutral', ambiguous_match: 'warn', id_conflict: 'bad', parse_error: 'bad' } as const;

/**
 * Карантин каталога: открытые случаи с подробностями. Видно, что именно пришло от источника (название, вид, год, серии, перекрёстные id, ссылка на страницу),
 * почему запись не встала в каталог и с какими тайтлами каталога она конфликтует; слияние и привязку решает отдельная ручка закреплений.
 */
export function QuarantinePanel() {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const q = useQuarantine();
  const ignore = useIgnoreQuarantine();
  return (
    <Panel title={t('catalog.quarantine.title')} aside={q.data ? t('catalog.quarantine.open', { count: q.data.open_total }) : undefined} flow>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data && q.data.items.length === 0 && <p>{t('catalog.quarantine.empty')}</p>}
      {q.data && q.data.items.length > 0 && (
        <DataTable
          aria-label={t('catalog.quarantine.title')}
          minWidth={860}
          columns={[
            { key: 'src', label: t('catalog.quarantine.source') },
            { key: 'record', label: t('catalog.quarantine.record') },
            { key: 'kind', label: t('catalog.quarantine.kind') },
            { key: 'reason', label: t('catalog.quarantine.reason') },
            { key: 'when', label: t('catalog.quarantine.when'), numeric: true },
            { key: 'act', label: '' },
          ]}
          rows={q.data.items.map((i) => {
            const s = i.source;
            const facts = [s?.kind, s?.year, s?.episodes_total != null ? t('catalog.quarantine.episodes', { count: s.episodes_total }) : null, s?.age_rating].filter(Boolean).join(' · ');
            return {
              key: String(i.id),
              cells: [
                <span key="s" className={styles.stack}>
                  <Badge tone="lav">{i.provider}</Badge>
                  {s?.url ? <ExternalLink href={s.url} className={styles.sub} aria-label={`${t('catalog.quarantine.openSource')}: ${i.provider} ${i.external_id}`}>{i.external_id}</ExternalLink> : <span className={styles.sub}>{i.external_id}</span>}
                </span>,
                s ? (
                  <span key="r" className={styles.stack}>
                    <b className={styles.name}>{s.name ?? s.name_orig ?? '—'}</b>
                    {s.name_orig && s.name_orig !== s.name && <span className={styles.sub}>{s.name_orig}</span>}
                    {facts && <span className={styles.sub}>{facts}</span>}
                    {s.cross_ids.length > 0 && <span className={styles.sub}>{s.cross_ids.join(' · ')}</span>}
                  </span>
                ) : '—',
                <Badge key="k" tone={KIND_TONE[i.kind as keyof typeof KIND_TONE] ?? 'neutral'}>{t(`catalog.quarantine.kinds.${i.kind}`, { defaultValue: i.kind })}</Badge>,
                <span key="d" className={styles.stack}>
                  <span>{i.detail ?? '—'}</span>
                  {i.candidate_titles.length > 0 && (
                    <span className={styles.sub}>
                      {t('catalog.quarantine.candidates')}:{' '}
                      {i.candidate_titles.map((c) => `#${c.title_id} ${c.name ?? c.name_orig ?? ''}${c.year ? ` (${c.year})` : ''}`).join('; ')}
                    </span>
                  )}
                </span>,
                dateTime(i.created_at),
                <Cluster key="a">
                  <Button variant="outline" size="sm" loading={ignore.isPending && ignore.variables === i.id} onClick={() => ignore.mutate(i.id, { onSuccess: () => toast.success(t('catalog.quarantine.ignored')), onError: () => toast.error(t('catalog.quarantine.failed')) })}>{t('catalog.quarantine.ignore')}</Button>
                </Cluster>,
              ],
            };
          })}
        />
      )}
    </Panel>
  );
}
