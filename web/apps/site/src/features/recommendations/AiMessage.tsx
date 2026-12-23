import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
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

/** Одно сообщение ленты: вопрос справа, ответ маскота с его подписью и карточками тайтлов. */
export function AiMessage({ message }: { message: ChatMessage }) {
  const { t } = useTranslation('site');
  const mine = message.role === 'user';
  return (
    <li className={mine ? styles.mine : styles.bot}>
      {!mine && message.persona && <MascotSign id={message.persona} compact />}
      <p className={styles.text}>{message.text}</p>
      {message.picks && message.picks.length > 0 && (
        <ul className={styles.picks} aria-label={t('recommendations.ai.picks')}>
          {message.picks.map((p, i) => <Pick key={p.id} title={p} index={i} />)}
        </ul>
      )}
    </li>
  );
}

/** «Думает…» с секундами ожидания: модели отвечают долго, счётчик показывает, что запрос жив. */
export function Thinking({ persona }: { persona: Persona }) {
  const { t } = useTranslation('site');
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const start = Date.now();
    const timer = setInterval(() => setSeconds(Math.floor((Date.now() - start) / 1000)), 1000);
    return () => clearInterval(timer);
  }, []);
  return (
    <li className={styles.thinking} role="status">
      <MascotSign id={persona} compact />
      <span className={styles.dots} aria-hidden="true"><i /><i /><i /></span>
      {t('recommendations.ai.thinking', { seconds })}
    </li>
  );
}
