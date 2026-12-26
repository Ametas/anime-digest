import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress } from '@anime-hub/ui';
import { type CSSProperties, type ReactNode, useId } from 'react';
import { MascotFigure } from '../look';
import type { InviteAnswer } from './hooks';
import { seasonPlace } from './seasonPlace';
import styles from './ReadInvite.module.css';

type Invite = components['schemas']['MangaInvite'];
type Coverage = components['schemas']['AnimeCoverage'];

/** Карточка маскота: фигура стоит за панелью, рядом заголовок и кто говорит, в панели реплика и действия. */
function Speech({ mascot, title, line, style, children }: { mascot: Invite['mascot']; title: string; line: string; style?: CSSProperties; children: ReactNode }) {
  const { t } = useTranslation('common');
  const head = useId();
  return (
    <section className={styles.invite} aria-labelledby={head} style={style}>
      <MascotFigure key={mascot} id={mascot} className={styles.figure} />
      <div className={styles.head}>
        <h3 id={head}>{title}</h3>
        <p><b>{t(`mascots.${mascot}.name`)}</b><span>{t(`mascots.${mascot}.role`)}</span></p>
      </div>
      <div className={styles.panel}>
        <p className={styles.line}>{line}</p>
        {children}
      </div>
    </section>
  );
}

interface AskProps {
  invite: Invite;
  coverage: Coverage | null;
  busy: boolean;
  failed: boolean;
  onAnswer: (answer: InviteAnswer) => void;
  style?: CSSProperties;
}

/** Маскот зовёт читать дальше. Если аниме разошлось с первоисточником или глава неизвестна, главным становится чтение с начала. */
export function ReadInvite({ invite, coverage: c, busy, failed, onAnswer, style }: AskProps) {
  const { t } = useTranslation('site');
  const place = c?.in_season?.next;
  const go = invite.next == null ? null : {
    answer: 'continue' as const,
    text: place
      ? t(invite.from_start ? 'diary.invite.anywayPlace' : 'diary.invite.continuePlace', { place: seasonPlace(t, place) })
      : t(invite.from_start ? 'diary.invite.anyway' : 'diary.invite.continue', { chapter: invite.next }),
  };
  const start = { answer: 'start' as const, text: t(invite.from_start ? (go ? 'diary.invite.fromStart' : 'diary.invite.add') : 'diary.invite.start') };
  const [main, other] = go && !invite.from_start ? [go, start] : [start, go];
  const covered = c?.to != null && c.total != null ? t(c.in_season ? 'diary.invite.coveredSeasons' : 'diary.invite.covered', { to: c.to, total: c.total }) : null;
  return (
    <Speech mascot={invite.mascot} title={t('diary.invite.title')} line={invite.line} style={style}>
      {covered && c?.to != null && c.total != null && (
        <div className={styles.covered}>
          <Progress value={(c.to / c.total) * 100} from={(((c.from ?? 1) - 1) / c.total) * 100} aria-label={covered} />
          <p>{covered}</p>
        </div>
      )}
      <Button variant="fill" loading={busy} onClick={() => onAnswer(main!.answer)}>{main!.text}</Button>
      <div className={styles.more}>
        {other && <Button disabled={busy} onClick={() => onAnswer(other.answer)}>{other.text}</Button>}
        <Button variant="ghost" disabled={busy} onClick={() => onAnswer('later')}>{t('diary.invite.later')}</Button>
      </div>
      {failed && <p role="alert">{t('diary.error')}</p>}
    </Speech>
  );
}

interface DoneProps {
  mascot: Invite['mascot'];
  line: string;
  /** Глава, на которой стоит отметка; 0 — читает с начала. */
  chapter: number;
  /** Откуда читать дальше, если главы считают внутри сезонов. */
  next?: components['schemas']['SeasonPlace'] | null;
  busy: boolean;
  onOpen: () => void;
  onUndo: () => void;
  style?: CSSProperties;
}

/** Согласился: манга в дневнике, можно открыть её или отменить. */
export function ReadAgreed({ mascot, line, chapter, next, busy, onOpen, onUndo, style }: DoneProps) {
  const { t } = useTranslation('site');
  return (
    <Speech mascot={mascot} title={t('diary.invite.agreed')} line={line} style={style}>
      <p className={styles.saved} role="status"><b>{t('diary.invite.saved')}</b><span>{chapter <= 0 ? t('diary.invite.savedStart') : next ? t('diary.invite.savedPlace', { place: seasonPlace(t, next) }) : t('diary.invite.savedAt', { chapter, next: chapter + 1 })}</span></p>
      <div className={styles.more}>
        <Button onClick={onOpen}>{t('diary.invite.open')}</Button>
        <Button variant="ghost" loading={busy} onClick={onUndo}>{t('diary.invite.undo')}</Button>
      </div>
    </Speech>
  );
}
