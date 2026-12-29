import { createSiteClient } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { ExternalLink, Panel, SkeletonList } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { SupportRow } from '../visits';
import styles from './Docs.module.css';

function useDataSources() {
  return useQuery({
    queryKey: ['public', 'sources'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/public/sources', { signal })).data!,
    staleTime: 300_000,
  });
}

/** Откуда у сайта данные: включённые источники от API и что берём у каждого. Незнакомый источник остаётся просто названием. */
export function SourcesScreen() {
  const { t } = useTranslation('site');
  const sources = useDataSources();
  return (
    <div className={styles.screen}>
      <p className={styles.lead}>{t('docs.sources.lead')}</p>
      {sources.isPending && <SkeletonList rows={4} aria-label={t('docs.sources.loading')} />}
      {sources.isError && <p role="alert">{t('docs.sources.error')}</p>}
      {sources.data && (
        <Panel>
          <dl className={styles.sources}>
            {sources.data.map((s) => ({ ...s, name: t(`docs.sources.names.${s.code}`, { defaultValue: s.name }) })).map((s) => (
              <div key={s.code}>
                <dt>{s.url ? <ExternalLink href={s.url}>{s.name}</ExternalLink> : s.name}</dt>
                <dd>{t(`docs.sources.use.${s.code}`, { defaultValue: '' })}</dd>
              </div>
            ))}
          </dl>
        </Panel>
      )}
      <Panel title={t('docs.sources.rightsTitle')}><p className={styles.text}>{t('docs.sources.rights')}</p></Panel>
      <SupportRow hint={t('docs.sources.supportHint')} />
    </div>
  );
}
