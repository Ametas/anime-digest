import { useFormat, useTranslation } from '@anime-hub/i18n';
import { DataTable, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';
import styles from './SystemScreen.module.css';

/**
 * Нарушения политики CSP сайта, сведённые по сигнатурам (S1): браузер не дал исполнить встроенный скрипт или загрузить чужой адрес.
 * Расширения браузера сюда не попадают (API их отбрасывает). Новая сигнатура приходит и в топик чата модерации.
 */
export function CspReports() {
  const { t } = useTranslation('admin');
  const { number, dateTime } = useFormat();
  const q = useQuery({
    queryKey: ['admin', 'csp-reports'],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/csp-reports', { signal })).data!,
    refetchInterval: 60_000,
  });
  return (
    <Panel title={t('system.csp.title')} aside={t('system.csp.aside')}>
      {q.isPending ? (
        <SkeletonRows rows={3} aria-label={t('common.loading')} />
      ) : q.isError ? (
        <p role="alert">{t('system.error')}</p>
      ) : q.data.items.length === 0 ? (
        <EmptyState title={t('system.csp.empty')}>{t('system.csp.emptyHint')}</EmptyState>
      ) : (
        <div className={styles.tables}>
          <DataTable
            aria-label={t('system.csp.title')}
            minWidth={640}
            columns={[
              { key: 'directive', label: t('system.csp.directive') },
              { key: 'blocked', label: t('system.csp.blocked') },
              { key: 'section', label: t('system.csp.section') },
              { key: 'sample', label: t('system.csp.sample') },
              { key: 'count', label: t('system.csp.count'), numeric: true },
              { key: 'last', label: t('system.csp.last') },
            ]}
            rows={q.data.items.map((x) => ({
              key: String(x.id),
              cells: [x.directive, x.source ? `${x.blocked} ← ${x.source}` : x.blocked, x.section, x.sample || '—', number(x.count), dateTime(x.last_seen)],
            }))}
          />
        </div>
      )}
    </Panel>
  );
}
