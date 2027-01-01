import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { OverlayButton, useMedia } from '@anime-hub/ui';
import { type CSSProperties, useId, useState } from 'react';
import { Link } from 'react-router';
import { TitleCover, titlePath } from '../diary';
import { MascotSign, voiceOf } from '../look';
import { mediaOf } from '../media';
import { useSimilar } from './hooks';
import styles from './MascotOpinion.module.css';

/** Сколько похожих называем: остальные в ленте ниже. */
const SIMILAR = 3;

/** «Похоже на»: первые из списка «С этим смотрят»; список пуст — строки нет. */
function SimilarRow({ titleId, guest }: { titleId: number; guest: boolean }) {
  const { t } = useTranslation('site');
  const items = useSimilar(titleId, guest).data?.items.slice(0, SIMILAR) ?? [];
  if (items.length === 0) return null;
  return (
    <div className={styles.similar}>
      <span>{t('titlePage.opinion.similar')}</span>
      {items.map((s) => (
        <Link key={s.id} to={titlePath(s.id, s.slug, mediaOf(s))}>
          <TitleCover title={s} bare compact className={styles.cover} />
          {s.name}
        </Link>
      ))}
    </div>
  );
}

/** «Мнение маскота» о тайтле. На телефоне — цитата из трёх строк, которая раскрывается нажатием в любом месте; на широком экране открыта сразу.
 *  Текст целиком в разметке всегда: сворачивает его только стиль. */
export function MascotOpinion({ opinion, titleId, guest }: { opinion: components['schemas']['MascotOpinion']; titleId: number; guest: boolean }) {
  const { t } = useTranslation('site');
  const phone = useMedia('(max-width: 52rem)');
  const [open, setOpen] = useState(false);
  const id = useId();
  const folded = phone && !open;
  return (
    <section className={styles.sec} aria-labelledby={`${id}-h`}>
      <div className={styles.card} data-folded={folded || undefined} style={{ '--voice': voiceOf(opinion.mascot) } as CSSProperties}>
        {phone && <OverlayButton aria-label={t(`titlePage.opinion.${open ? 'close' : 'open'}`)} aria-expanded={open} aria-controls={`${id}-t`} className={styles.toggle} onClick={() => setOpen((v) => !v)} />}
        <h2 id={`${id}-h`}><MascotSign id={opinion.mascot} as="opinion" /></h2>
        <p id={`${id}-t`} className={styles.text}>{opinion.text}</p>
        {!folded && <SimilarRow titleId={titleId} guest={guest} />}
        {!folded && <p className={styles.note}>{t('titlePage.opinion.note')}</p>}
      </div>
    </section>
  );
}
