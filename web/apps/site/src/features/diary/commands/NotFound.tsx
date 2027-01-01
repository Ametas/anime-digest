import { createSiteClient } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field } from '@anime-hub/ui';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import { fromSourceHit, type Hit, MAX_QUERY, MIN_QUERY, seedOf } from '../../search/model';
import type { CommandQuestion } from './model';
import { OptionRow } from './OptionRow';
import type { Talk } from './talk';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

const SHOWN = 5;

/** «Не нашёл тайтл»: уточнить название или поискать у источника. Поиск идёт только по нажатию и мимо кеша запросов: это часть разговора. */
export function NotFound({ question, talk, busy }: { question: CommandQuestion; talk: Talk; busy: boolean }) {
  const { t } = useTranslation('site');
  const { episodes } = useCommandText();
  const [name, setName] = useState(question.query ?? '');
  const [found, setFound] = useState<Hit[] | 'pending' | 'failed'>();
  const request = useRef<AbortController>(undefined);
  useEffect(() => () => request.current?.abort(), []);
  const query = name.trim();
  const short = query.length < MIN_QUERY;

  function submit(e: FormEvent) {
    e.preventDefault();
    if (query && !busy) void talk.edit({ id: question.id, query });
  }
  async function search() {
    request.current?.abort();
    const mine = request.current = new AbortController();
    setFound('pending');
    try {
      const { data } = await createSiteClient().GET('/v1/catalog/source-search', { params: { query: { q: query, limit: SHOWN } }, signal: mine.signal });
      if (mine.signal.aborted) return;
      const failed = data!.status !== 'ok' && data!.status !== 'empty';
      setFound(failed ? 'failed' : data!.items.map(fromSourceHit).filter((h) => h.titleId != null || h.canAdd));
    } catch {
      if (!mine.signal.aborted) setFound('failed');
    }
  }
  const choose = (hit: Hit) => talk.edit({ id: question.id, select: hit.titleId != null ? { title_id: hit.titleId } : { source: hit.source!.code, external_id: hit.source!.externalId } });
  return (
    <form className={styles.form} onSubmit={submit}>
      <Field label={t('commands.edit.name')} value={name} maxLength={MAX_QUERY} autoComplete="off" onChange={(e) => { setName(e.target.value); setFound(undefined); }} />
      <div className={styles.actions}>
        <Button size="sm" type="submit" variant="fill" disabled={!query || busy}>{t('commands.edit.find')}</Button>
        <Button size="sm" loading={found === 'pending'} disabled={short || busy} onClick={() => void search()}>{t('commands.source.search')}</Button>
      </div>
      {found === 'failed' && <p role="alert">{t('commands.source.failed')}</p>}
      {Array.isArray(found) && (found.length === 0 ? <p role="status">{t('commands.source.empty')}</p> : (
        <ul className={styles.options}>
          {found.map((hit) => (
            <OptionRow key={hit.key} name={hit.name} image={hit.image} seed={hit.titleId ?? seedOf(hit.key)} disabled={busy} choose={() => void choose(hit)}
              meta={[hit.year, hit.episodes != null && episodes(hit.episodes), hit.inDiary && t(`diary.status.${hit.inDiary}`)].filter(Boolean).join(' · ')} />
          ))}
        </ul>
      ))}
    </form>
  );
}
