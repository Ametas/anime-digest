import { useTranslation } from '@anime-hub/i18n';
import { Appear, BrandMark, Button, reducedMotion } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { LoginButton } from './LoginButton';
import styles from './Landing.module.css';
import demo from './Demos.module.css';

interface Message { title: string; text: string; buttons: string[] }

const TYPING_MS = 900;
const GAP_MS = 700;

/** Как выглядит бот: когда телефон попадает в окно, бот «печатает» и присылает сообщения по одному. Кнопки под сообщением отмечаются нажатием. */
export function TelegramDemo() {
  const { t } = useTranslation('site');
  const messages = t('landing.telegram.messages', { returnObjects: true }) as Message[];
  const [started, setStarted] = useState(false);
  const [count, setCount] = useState(0);
  const [pressed, setPressed] = useState<ReadonlySet<string>>(new Set());
  const typing = started && count < messages.length;
  useEffect(() => {
    if (!typing) return;
    const still = reducedMotion();
    const timer = window.setTimeout(() => setCount((c) => c + 1), still ? 0 : TYPING_MS + (count > 0 ? GAP_MS : 0));
    return () => window.clearTimeout(timer);
  }, [typing, count]);
  const press = (key: string) => setPressed((s) => new Set(s).add(key));
  return (
    <section id="telegram" className={`${styles.section} ${styles.split}`} aria-labelledby="landing-telegram">
      <Appear className={styles.head}>
        <h2 id="landing-telegram" className={styles.h2}>{t('landing.telegram.title')}</h2>
        <p className={styles.lead}>{t('landing.telegram.lead')}</p>
        <div className={styles.acts}><LoginButton /></div>
      </Appear>
      <Appear delay={150} onShown={() => setStarted(true)} className={demo.phone} role="group" aria-label={t('landing.telegram.phone')}>
        <div className={demo.chatHead}>
          <BrandMark aria-hidden="true">A</BrandMark>
          <div className={demo.rowText}><b>{t('title')}</b><small>{t('landing.telegram.bot')}</small></div>
        </div>
        <ol className={demo.chat} aria-live="polite">
          {messages.slice(0, count).map((m, i) => (
            <li key={m.title} className={demo.bubble}>
              <b>{m.title}</b>
              <span>{m.text}</span>
              <div className={demo.kbd}>
                {m.buttons.map((b) => {
                  const key = `${i}:${b}`;
                  return <Button key={key} size="sm" variant={pressed.has(key) ? 'fill' : 'outline'} aria-pressed={pressed.has(key)} onClick={() => press(key)}>{b}</Button>;
                })}
              </div>
            </li>
          ))}
        </ol>
        {typing && <span className={demo.typing} role="img" aria-label={t('landing.telegram.typing')}><i /><i /><i /></span>}
      </Appear>
    </section>
  );
}
