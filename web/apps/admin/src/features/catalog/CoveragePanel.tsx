import { useFormat, useTranslation } from '@anime-hub/i18n';
import { DataTable, Panel, SkeletonTiles, Stat } from '@anime-hub/ui';
import { Tiles } from '../../shared/Tiles';
import { useFranchiseCoverage } from './hooks';

/** Охват франшиз в каталоге: сколько видимых тайтлов лежит во франшизах, сколько одиночных и у скольких не известна побочность. */
export function CoveragePanel() {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const q = useFranchiseCoverage();
  if (q.isPending) return <Panel title={t('catalog.coverage.title')} aside={t('catalog.coverage.aside')} flow><SkeletonTiles count={6} compact aria-label={t('common.loading')} /></Panel>;
  if (q.isError) return <Panel title={t('catalog.coverage.title')}><p role="alert">{t('catalog.coverage.error')}</p></Panel>;
  const c = q.data;
  const pct = (part: number, whole: number) => (whole === 0 ? 0 : Math.round((part / whole) * 100));
  return (
    <Panel title={t('catalog.coverage.title')} aside={t('catalog.coverage.aside')} flow>
      <Tiles dense>
        <Stat compact label={t('catalog.coverage.titles')} value={number(c.titles)} />
        <Stat compact label={t('catalog.coverage.withFranchise')} value={number(c.with_franchise)} hint={t('catalog.coverage.share', { percent: pct(c.with_franchise, c.titles) })} />
        <Stat compact label={t('catalog.coverage.alone')} value={number(c.alone)} hint={`${t('catalog.coverage.aloneTv')}: ${number(c.alone_tv)}`} />
        <Stat compact label={t('catalog.coverage.lost')} value={number(c.alone_with_slug)} hint={`${t('catalog.coverage.aloneTv')}: ${number(c.alone_with_slug_tv)} · ${t('catalog.coverage.lostKnown')}: ${number(c.alone_slug_known)}`} />
        <Stat compact label={t('catalog.coverage.franchises')} value={number(c.franchises)} />
        <Stat compact label={t('catalog.coverage.multi')} value={number(c.multi)} />
        <Stat compact label={t('catalog.coverage.multiTitles')} value={number(c.multi_titles)} hint={t('catalog.coverage.shareMulti', { percent: pct(c.multi_titles, c.titles) })} />
        <Stat compact label={t('catalog.coverage.main')} value={number(c.flag_main)} />
        <Stat compact label={t('catalog.coverage.side')} value={number(c.flag_side)} />
        <Stat compact label={t('catalog.coverage.unknown')} value={number(c.flag_unknown)} hint={t('catalog.coverage.multiUnknown') + `: ${number(c.multi_with_unknown)}`} />
      </Tiles>
      <DataTable
        aria-label={t('catalog.coverage.byProvider')}
        minWidth={420}
        columns={[
          { key: 'provider', label: t('catalog.coverage.provider') },
          { key: 'titles', label: t('catalog.coverage.providerTitles'), numeric: true },
          { key: 'keys', label: t('catalog.coverage.providerKeys'), numeric: true },
        ]}
        rows={c.by_provider.map((p) => ({ key: p.provider, cells: [p.provider, number(p.titles), number(p.franchise_keys)] }))}
      />
    </Panel>
  );
}
