import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, FileDrop, Progress } from '@anime-hub/ui';
import { useState } from 'react';
import styles from '../Demos.module.css';

const MATCH = 96;

/** «Что за аниме по кадру» без входа: выбранный кадр никуда не отправляется, показываем пример ответа. */
export function FrameDemo() {
  const { t, i18n } = useTranslation('site');
  const [found, setFound] = useState(false);
  const percent = new Intl.NumberFormat(i18n.language, { style: 'percent' }).format(MATCH / 100);
  if (!found) {
    return (
      <div className={styles.stack}>
        <FileDrop label={t('landing.features.frame.pick')} accept="image/*" onFiles={() => setFound(true)}>
          {t('landing.features.frame.drop')}
        </FileDrop>
        <Button variant="link" size="sm" onClick={() => setFound(true)}>{t('landing.features.frame.pick')}</Button>
      </div>
    );
  }
  return (
    <div className={`${styles.stack} ${styles.enter}`}>
      <div className={styles.frame} aria-hidden="true" />
      <div className={styles.hit}>
        <div className={styles.rowText}>
          <b>{t('landing.features.frame.hit')}</b>
          <small>{t('landing.features.frame.at')}</small>
          <Progress value={MATCH} aria-label={t('landing.features.frame.match', { value: percent })} />
        </div>
        <Badge tone="ok">{t('landing.features.frame.match', { value: percent })}</Badge>
      </div>
      <Button size="sm" onClick={() => setFound(false)}>{t('landing.features.frame.again')}</Button>
    </div>
  );
}
