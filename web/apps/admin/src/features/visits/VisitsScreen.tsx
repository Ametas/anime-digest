import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, EmptyState, Segmented, SkeletonTiles } from '@anime-hub/ui';
import { useSearchParams } from 'react-router';
import { ChipRow } from '../../shared/ChipRow';
import { ScreenGrid } from '../../shared/ScreenGrid';
import { FunnelPanel, HoursPanel } from './Habits';
import { type Audience, type Filters, useExport, useReport } from './hooks';
import { Journal } from './Journal';
import { useLabels } from './labels';
import { Shares } from './Shares';
import { CohortsPanel, OriginsPanel, PagesPanel, TitlesPanel } from './Tables';
import { Totals } from './Totals';
import { Trend } from './Trend';
import styles from './VisitsScreen.module.css';

const PERIODS = ['1', '7', '30', '90'] as const;
const AUDIENCES = ['guest', 'user'] as const satisfies readonly Audience[];

/** Раздел «Аналитика»: сводка посещений и журнал визитов. Отборы живут в адресе: ссылку можно обновить и отправить. */
export function VisitsScreen() {
  const { t } = useTranslation('admin');
  const [params, setParams] = useSearchParams();
  const labels = useLabels();
  const days = PERIODS.find((p) => p === params.get('days')) ?? '30';
  const who = AUDIENCES.find((a) => a === params.get('who'));
  const raw = params.get('u');
  const person = raw && /^\d{1,15}$/.test(raw) ? Number(raw) : null;
  const filters: Filters = { days: Number(days), ...(who ? { who } : {}), staff: params.get('staff') === '1' };
  const report = useReport(filters);
  const file = useExport(filters);
  const put = (key: string, value: string | null) => setParams((old) => {
    if (value === null) old.delete(key);
    else old.set(key, value);
    return old;
  }, { replace: true });

  return (
    <div className={styles.screen}>
      <div className={styles.filters}>
        <Segmented size="sm" aria-label={t('visits.filters.period')} value={days} onValueChange={(v) => put('days', v)} options={PERIODS.map((p) => ({ value: p, label: t(`visits.filters.days.${p}`) }))} />
        <Segmented size="sm" aria-label={t('visits.filters.who')} value={who ?? 'all'} onValueChange={(v) => put('who', v === 'all' ? null : v)} options={(['all', ...AUDIENCES] as const).map((a) => ({ value: a, label: t(`visits.filters.${a}`) }))} />
        <ChipRow label={t('visits.filters.staffLabel')}>
          <Chip pressed={filters.staff} onPressedChange={(on) => put('staff', on ? '1' : null)}>{t('visits.filters.staff')}</Chip>
        </ChipRow>
        <Button size="sm" loading={file.isPending} onClick={() => file.mutate()}>{t('visits.export.button')}</Button>
      </div>
      {file.isError && <p role="alert">{t('visits.export.error')}</p>}
      {report.isPending && <SkeletonTiles count={8} aria-label={t('common.loading')} />}
      {report.isError && <p role="alert">{t('visits.error')}</p>}
      {report.data && report.data.totals.visits === 0 && report.data.previous.visits === 0 && <EmptyState title={t('visits.nothing.title')}>{t('visits.nothing.hint')}</EmptyState>}
      {report.data && report.data.totals.visits > 0 && (
        <div className={styles.screen} aria-busy={report.isPlaceholderData}>
          <Totals report={report.data} />
          <Trend report={report.data} />
          <ScreenGrid>
            <Shares title={t('visits.sourcesTitle')} items={report.data.sources} label={labels.source} />
            <OriginsPanel report={report.data} />
            <FunnelPanel report={report.data} />
          </ScreenGrid>
          <PagesPanel report={report.data} />
          <ScreenGrid>
            <TitlesPanel report={report.data} />
            <Shares title={t('visits.actionsTitle')} aside={t('visits.actionsNote')} items={report.data.actions} label={labels.action} />
            <HoursPanel report={report.data} />
          </ScreenGrid>
          <CohortsPanel report={report.data} />
          <ScreenGrid>
            <Shares title={t('visits.countriesTitle')} items={report.data.countries} label={labels.country} />
            <Shares title={t('visits.browsersTitle')} items={report.data.browsers} label={labels.other} />
            <div className={styles.screen}>
              <Shares title={t('visits.devicesTitle')} items={report.data.devices} label={labels.device} />
              <Shares title={t('visits.systemsTitle')} items={report.data.systems} label={labels.other} />
            </div>
          </ScreenGrid>
        </div>
      )}
      <Journal filters={filters} person={person} onReset={() => put('u', null)} />
    </div>
  );
}
