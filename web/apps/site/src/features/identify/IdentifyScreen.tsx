import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, FileDrop, SkeletonList, useRise } from '@anime-hub/ui';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { Link } from 'react-router';
import { TitleCover, useOpenTitle } from '../diary';
import { useAddToDiary } from '../search';
import { cropFrame } from './crop';
import { useIdentify, useIdentifyStatus, usePasteImage } from './hooks';
import { formatAt, type IdentifyItem } from './model';
import styles from './IdentifyScreen.module.css';

function ResultCard({ item }: { item: IdentifyItem }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const add = useAddToDiary();
  const { openTitle } = useOpenTitle();
  const { title } = item;
  const scene = [
    item.episode ? t('identify.episode', { episode: item.episode }) : null,
    item.at_seconds != null ? formatAt(item.at_seconds) : null,
    t('identify.similarity', { value: Math.round(item.similarity * 100) }),
  ].filter(Boolean).join(' · ');
  return (
    <li {...rise} data-row className={styles.card}>
      {title ? <TitleCover className={styles.cover} title={title} bare /> : <span aria-hidden="true" />}
      <div className={styles.body}>
        <div className={styles.badges}>
          <Badge tone={item.confidence === 'sure' ? 'ok' : 'neutral'}>{t(`identify.confidence.${item.confidence}`)}</Badge>
        </div>
        {title
          ? <Button variant="row" className={styles.name} onClick={() => openTitle(title.id)}>{title.name}</Button>
          : <b className={styles.name}>{item.name}</b>}
        <p className={styles.meta}>{scene}</p>
        {title ? (
          add.isSuccess
            ? <Badge className={styles.add}>{t('identify.added')}</Badge>
            : <Button size="sm" className={styles.add} loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id: title.id })}>{t('diary.preview.add')}</Button>
        ) : (
          <p className={styles.meta}>{t('identify.notInCatalog')} <Link to="/search">{t('identify.findInSearch')}</Link></p>
        )}
      </div>
    </li>
  );
}

/**
 * «Что за аниме»: кадр выбирают, перетаскивают или вставляют из буфера; ответ — до трёх вариантов с серией, временем сцены и уверенностью. Если не нашлось, предлагается
 * вторая попытка без подписи серии и кнопок плеера (обрезка в браузере). Лимиты и правила видимости решает API, здесь только подсказки.
 */
export function IdentifyScreen() {
  const { t } = useTranslation('site');
  const status = useIdentifyStatus();
  const identify = useIdentify();
  const [frame, setFrame] = useState<File | null>(null);
  const [cropError, setCropError] = useState(false);
  // адрес превью создаётся вместе с кадром и освобождается, когда кадр сменился или экран закрыт
  const url = useMemo(() => (frame ? URL.createObjectURL(frame) : null), [frame]);
  useEffect(() => () => { if (url) URL.revokeObjectURL(url); }, [url]);
  const pick = useCallback((file: File) => {
    setFrame(file);
    setCropError(false);
    identify.mutate({ image: file, cropped: false });
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  usePasteImage(pick, !identify.isPending);
  const retryCropped = async () => {
    if (!frame) return;
    const blob = await cropFrame(frame).catch(() => null);
    if (!blob) return setCropError(true);
    setCropError(false);
    identify.mutate({ image: blob, cropped: true });
  };
  const result = identify.data;
  const err = identify.error instanceof ApiError ? identify.error : null;
  const left = status.data?.left;
  const canRetry = frame && !identify.isPending && !result?.cropped && (result?.status === 'not_found' || result?.status === 'ambiguous' || result?.items.every((i) => i.confidence === 'maybe'));
  return (
    <div className={styles.screen}>
      <FileDrop label={t('identify.drop.label')} accept="image/jpeg,image/png,image/webp,image/gif" disabled={identify.isPending} onFiles={([f]) => f && pick(f)}>
        <b>{t('identify.drop.title')}</b>
        <span>{t('identify.drop.hint')}</span>
      </FileDrop>
      <p className={styles.hint}>{t('identify.privacy')}</p>
      {left != null && status.data && <p className={styles.hint}>{t('identify.left', { left, total: status.data.per_day })}</p>}
      {url && <img className={styles.preview} src={url} alt={t('identify.preview')} />}
      {identify.isPending && <SkeletonList rows={3} thumb="cover" trailing aria-label={t('identify.searching')} />}
      {err && <p role="alert" className={styles.error}>{err.status === 429 ? t('identify.errors.busy') : err.status === 400 ? t('identify.errors.bad') : t('identify.errors.down')}</p>}
      {result && result.items.length > 0 && (
        <>
          {result.status === 'ambiguous' && <p className={styles.hint} role="status">{t('identify.ambiguous')}</p>}
          <ul className={styles.list} aria-label={t('identify.results')}>{result.items.map((item) => <ResultCard key={`${item.name}-${item.episode}`} item={item} />)}</ul>
        </>
      )}
      {result && result.items.length === 0 && (
        <EmptyState title={t('identify.notFound.title')}>
          <p>{t('identify.notFound.hint')}</p>
        </EmptyState>
      )}
      {canRetry && (
        <div className={styles.row}>
          <Button variant="ghost" onClick={() => void retryCropped()}>{t('identify.retryCropped')}</Button>
          <span className={styles.hint}>{t('identify.retryHint')}</span>
        </div>
      )}
      {cropError && <p role="alert" className={styles.error}>{t('identify.errors.crop')}</p>}
    </div>
  );
}
