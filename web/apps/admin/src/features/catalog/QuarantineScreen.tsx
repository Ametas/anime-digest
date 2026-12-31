import type { components } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, ExternalLink, Field, FormGrid, Panel, Sheet, SkeletonRows, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { PickList } from '../../shared/PickList';
import { Screen } from '../../shared/Screen';
import { Aside, Split } from '../../shared/Split';
import { useIgnoreQuarantine, usePin, useQuarantine } from './hooks';
import { OperationsPanel } from './OperationsPanel';
import styles from './Quarantine.module.css';

type Case = components['schemas']['QuarantineItem'];
const KIND_TONE = { unknown_entity: 'neutral', ambiguous_match: 'warn', id_conflict: 'bad', parse_error: 'bad' } as const;
const nameOf = (i: Case) => i.source?.name ?? i.source?.name_orig ?? i.external_id;

function useKind() {
  const { t } = useTranslation('admin');
  return (kind: string) => t(`catalog.quarantine.kinds.${kind}`, { defaultValue: kind });
}

/** Что пришло от источника: название, вид, год, серии и перекрёстные id. */
function Record({ item: i }: { item: Case }) {
  const { t } = useTranslation('admin');
  const s = i.source;
  if (!s) return null;
  const facts = [s.kind, s.year, s.episodes_total != null ? t('catalog.quarantine.episodes', { count: s.episodes_total }) : null, s.age_rating].filter(Boolean).join(' · ');
  return (
    <div className={styles.stack}>
      {s.name_orig && s.name_orig !== s.name && <span>{s.name_orig}</span>}
      {facts && <span className={styles.sub}>{facts}</span>}
      {s.cross_ids.length > 0 && <span className={styles.sub}>{s.cross_ids.join(' · ')}</span>}
      {s.url && <ExternalLink href={s.url} className={styles.sub}>{t('catalog.quarantine.openSource')}: {i.provider} {i.external_id}</ExternalLink>}
    </div>
  );
}

/** Один случай: запись источника, похожие тайтлы каталога и решение — «это он», свой ID или пропустить. */
function CaseCard({ item: i }: { item: Case }) {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const kind = useKind();
  const ignore = useIgnoreQuarantine();
  const pin = usePin();
  const [own, setOwn] = useState('');
  const busy = ignore.isPending || pin.isPending;
  const failed = () => toast.error(t('catalog.quarantine.failed'));
  const link = (title_id: number) => pin.mutate({ title_id, provider: i.provider, external_id: i.external_id }, { onSuccess: () => toast.success(t('catalog.quarantine.pinned')), onError: failed });
  return (
    <Panel title={nameOf(i)} aside={`${i.provider} · ${dateTime(i.created_at)}`} flow>
      <div><Badge tone={KIND_TONE[i.kind as keyof typeof KIND_TONE] ?? 'neutral'}>{kind(i.kind)}</Badge></div>
      <Record item={i} />
      {i.detail && <p>{i.detail}</p>}
      {i.candidate_titles.length > 0 && (
        <section className={styles.stack} aria-label={t('catalog.quarantine.candidates')}>
          <b>{t('catalog.quarantine.candidates')}</b>
          <ul className={styles.candidates}>
            {i.candidate_titles.map((c) => (
              <li key={c.title_id}>
                <span className={styles.stack}><b>{c.name ?? c.name_orig ?? `#${c.title_id}`}</b><span className={styles.sub}>{[`#${c.title_id}`, c.kind, c.year].filter(Boolean).join(' · ')}</span></span>
                <Button size="sm" disabled={busy} loading={pin.isPending && pin.variables.title_id === c.title_id} aria-label={t('catalog.quarantine.itIs', { name: c.name ?? c.name_orig ?? c.title_id })} onClick={() => link(c.title_id)}>{t('catalog.quarantine.match')}</Button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <FormGrid aria-label={t('catalog.quarantine.own')} onSubmit={(e) => { e.preventDefault(); if (/^[1-9]\d{0,17}$/.test(own.trim()) && !busy) link(Number(own)); }}
        actions={<>
          <Button type="submit" disabled={busy || !/^[1-9]\d{0,17}$/.test(own.trim())}>{t('catalog.quarantine.pin')}</Button>
          <Button variant="ghost" disabled={busy} loading={ignore.isPending} onClick={() => ignore.mutate(i.id, { onSuccess: () => toast.success(t('catalog.quarantine.ignored')), onError: failed })}>{t('catalog.quarantine.ignore')}</Button>
        </>}>
        <Field label={t('catalog.quarantine.own')} inputMode="numeric" value={own} onChange={(e) => setOwn(e.target.value)} />
      </FormGrid>
    </Panel>
  );
}

/** «Карантин»: спорные записи источников списком и карточка с решением. Решённый случай сворачивается, открывается следующий. */
export function QuarantineScreen() {
  const { t } = useTranslation('admin');
  const kind = useKind();
  const q = useQuarantine();
  const [picked, setPicked] = useState<string | null>(null);
  const [manual, setManual] = useState(false);
  const items = q.data?.items ?? [];
  const now = items.find((i) => String(i.id) === picked) ?? items[0];
  return (
    <Screen actions={<>
      {q.data && q.data.open_total > 0 && <span>{t('catalog.quarantine.open', { count: q.data.open_total })}</span>}
      <Button size="sm" onClick={() => setManual(true)}>{t('catalog.ops.title')}</Button>
    </>}>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data && items.length === 0 && <EmptyState title={t('catalog.quarantine.empty')}>{t('catalog.quarantine.emptyHint')}</EmptyState>}
      {now && (
        <Split kind="list">
          <PickList label={t('catalog.quarantine.title')} value={String(now.id)} onPick={setPicked} items={items.map((i) => ({ key: String(i.id), title: nameOf(i), hint: `${i.provider} · ${kind(i.kind)}` }))} />
          <Aside id={String(now.id)}><CaseCard item={now} /></Aside>
        </Split>
      )}
      <Sheet open={manual} onOpenChange={setManual} title={t('catalog.ops.title')} closeLabel={t('catalog.ops.close')} size="narrow"><OperationsPanel /></Sheet>
    </Screen>
  );
}
