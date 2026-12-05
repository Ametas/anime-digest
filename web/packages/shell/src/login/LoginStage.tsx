import { BrandMark, Badge, resetRise, useEnterAnimation, useRise, useTyper } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import styles from './LoginStage.module.css';

interface Props {
  /** Название сервиса: заголовок страницы. */
  title: string;
  /** Короткое пояснение под названием. */
  lead: string;
  /** Метки возможностей под пояснением. */
  chips?: readonly string[];
  /** Слова, которые «печатаются» после подписи; пустой список — строки нет. Декор: скринридеру не читается. */
  typed?: { prefix: string; words: readonly string[] };
  /** Украшения знака (корона, праздничный колпак): декор сайта, админка их не передаёт. */
  mark?: ReactNode;
  /** Карточка входа: виджет и сообщения. */
  children: ReactNode;
}

/**
 * Каркас страницы входа: знак, название, пояснение, карточка входа. Блоки выезжают по очереди, как на экранах приложения,
 * на фоне плавает мягкое свечение. Одна вёрстка на сайт и админку; тексты приходят снаружи.
 */
export function LoginStage({ title, lead, chips = [], typed, mark, children }: Props) {
  // очередь появления начинается с нуля до монтирования блоков
  useState(() => { resetRise(); });
  useEnterAnimation('login');
  const markRise = useRise();
  const titleRise = useRise();
  const leadRise = useRise();
  const chipsRise = useRise();
  const cardRise = useRise();
  const typedText = useTyper(typed?.words ?? [], !!typed);
  return (
    <main className={styles.stage}>
      <span className={styles.glow} aria-hidden="true" />
      <div className={styles.col}>
        <div {...markRise} className={styles.mark}>
          <BrandMark size="lg" aria-hidden="true">A{mark}</BrandMark>
        </div>
        <h1 {...titleRise} className={styles.title}>{title}<i aria-hidden="true">.</i></h1>
        <p {...leadRise} className={styles.lead}>{lead}</p>
        {(chips.length > 0 || typed) && (
          <div {...chipsRise} className={styles.chips}>
            {chips.map((c) => <Badge key={c} tone="lav">{c}</Badge>)}
            {typed && typedText && <span className={styles.typed} aria-hidden="true">{typed.prefix} {typedText}<span className={styles.caret} /></span>}
          </div>
        )}
        <div {...cardRise} className={styles.card}>{children}</div>
      </div>
    </main>
  );
}
