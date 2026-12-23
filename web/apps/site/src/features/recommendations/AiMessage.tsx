import { useTranslation } from '@anime-hub/i18n';
import { Button, useTypeOut } from '@anime-hub/ui';
import { type CSSProperties, useEffect, useState } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import { MascotSign } from '../look';
import type { ChatMessage, Persona, TitleBrief } from './model';
import styles from './AiChat.module.css';

/** Тайтл, названный маскотом и найденный в каталоге: открывается в шторке по клику на всю карточку. */
function Pick({ title, index }: { title: TitleBrief; index: number }) {
  const { t } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year].filter(Boolean).join(' · ');
  return (
    <li data-row data-glass className={styles.pick} style={{ '--i': index } as CSSProperties}>
      <TitleCover className={styles.pickCover} title={title} bare compact />
      <div className={styles.pickBody}>
        <Button variant="row" className={styles.pickName} onClick={() => openTitle(title.id)}>{title.name}</Button>
        {meta && <span className={styles.pickMeta}>{meta}</span>}
      </div>
    </li>
  );
}

/** Продолжить одним нажатием: частые уточнения к совету. */
function Followups({ onAsk }: { onAsk: (question: string) => void }) {
  const { t } = useTranslation('site');
  const questions = t('recommendations.ai.followups', { returnObjects: true }) as string[];
  return (
    <ul className={styles.followups} aria-label={t('recommendations.ai.followupsLabel')}>
      {questions.map((q) => <li key={q}><Button size="sm" variant="ghost" onClick={() => onAsk(q)}>{q}</Button></li>)}
    </ul>
  );
}

/**
 * Ответ маскота печатается по словам; карточки и уточнения выходят, когда он договорил. Скринридер получает текст сразу целиком, без повторов по слову.
 */
function Answer({ message, onAsk }: { message: ChatMessage; onAsk?: (question: string) => void }) {
  const { t } = useTranslation('site');
  const { shown, typing, finish } = useTypeOut(message.text, { by: 'word' });
  const picks = message.picks ?? [];
  return (
    <li className={styles.bot}>
      <div className={styles.sign}>
        {message.persona && <MascotSign id={message.persona} compact />}
        {typing && <Button variant="link" size="sm" className={styles.skip} onClick={finish}>{t('recommendations.ai.skip')}</Button>}
      </div>
      {typing ? (
        <>
          <p className={styles.sr}>{message.text}</p>
          <p className={styles.text} aria-hidden="true">{shown}<i className={styles.caret} /></p>
        </>
      ) : <p className={styles.text}>{message.text}</p>}
      {!typing && picks.length > 0 && (
        <ul className={styles.picks} aria-label={t('recommendations.ai.picks')}>
          {picks.map((p, i) => <Pick key={p.id} title={p} index={i} />)}
        </ul>
      )}
      {!typing && onAsk && !message.refused && <Followups onAsk={onAsk} />}
    </li>
  );
}

/** Одно сообщение ленты: вопрос справа, ответ маскота с его подписью. `onAsk` — последнее сообщение, под ним можно продолжить. */
export function AiMessage({ message, onAsk }: { message: ChatMessage; onAsk?: (question: string) => void }) {
  if (message.role === 'assistant') return <Answer message={message} onAsk={onAsk} />;
  return <li className={styles.mine}><p className={styles.text}>{message.text}</p></li>;
}

/** Как часто маскот меняет фразу, пока думает. */
const PHRASE_SECONDS = 5;

/**
 * Маскот думает: его собственные фразы по очереди и секунды ожидания (модели отвечают долго, счётчик показывает, что запрос жив). Стоит там же, где
 * появится ответ, поэтому подпись при его приходе не прыгает.
 */
export function Thinking({ persona }: { persona: Persona }) {
  const { t } = useTranslation('site');
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const start = Date.now();
    const timer = setInterval(() => setSeconds(Math.floor((Date.now() - start) / 1000)), 1000);
    return () => clearInterval(timer);
  }, []);
  const phrases = t(`mascots.${persona}.thinking`, { ns: 'common', returnObjects: true }) as string[];
  const phrase = phrases[Math.floor(seconds / PHRASE_SECONDS) % phrases.length];
  return (
    <li className={styles.bot}>
      <MascotSign id={persona} compact />
      <p className={styles.sr} role="status">{t('recommendations.ai.thinking')}</p>
      <p className={styles.thinking} aria-hidden="true">
        <span className={styles.dots}><i /><i /><i /></span>
        <span key={phrase} className={styles.phrase}>{phrase}</span>
        <span>{t('recommendations.ai.seconds', { seconds })}</span>
      </p>
    </li>
  );
}
