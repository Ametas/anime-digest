import type { components } from '@anime-hub/api/site';
import type { CSSProperties } from 'react';
import { useNavigate } from 'react-router';
import { useAnswerInvite, useRemoveEntry } from './hooks';
import { ReadAgreed, ReadInvite } from './ReadInvite';
import { ReadOn } from './ReadOn';
import { titlePath } from './titlePath';

interface Props {
  card: components['schemas']['TitleCard'];
  /** Открыть мангу на месте (в шторке); без него — на её странице. */
  onOpen?: (id: number) => void;
  heading?: 'h2' | 'h4';
  className?: string;
  style?: CSSProperties;
}

/** Что дальше после аниме: сразу после последней серии маскот зовёт в мангу, а в остальное время стоит обычная строка «Читать дальше». */
export function ReadNext({ card, onOpen, heading, className, style }: Props) {
  const answer = useAnswerInvite(card.title.id);
  const remove = useRemoveEntry();
  const navigate = useNavigate();
  const done = answer.data;
  const coverage = card.title.adapted_from?.[0]?.coverage ?? null;
  if (done?.entry && done.mascot && done.line) {
    const { title, progress } = done.entry;
    return (
      <div className={className} style={style}>
        <ReadAgreed
          mascot={done.mascot} line={done.line} chapter={progress} next={coverage?.in_season?.next} busy={remove.isPending}
          onOpen={() => (onOpen ? onOpen(title.id) : navigate(titlePath(title.id, title.slug, 'manga')))}
          onUndo={() => remove.mutate(title.id, { onSuccess: () => { answer.reset(); void answer.refresh(); } })}
        />
      </div>
    );
  }
  if (card.invite) {
    return (
      <div className={className} style={style}>
        <ReadInvite invite={card.invite} coverage={coverage} busy={answer.isPending} failed={answer.isError} onAnswer={(a) => answer.mutate(a)} />
      </div>
    );
  }
  return <ReadOn sources={card.title.adapted_from} onOpen={onOpen} heading={heading} className={className} style={style} />;
}
