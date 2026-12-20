import { useTranslation } from '@anime-hub/i18n';
import { Select } from '@anime-hub/ui';
import { useState } from 'react';
import styles from '../Demos.module.css';
import { useTypeOut } from './useTypeOut';

/** Маскоты сервиса (общий список, имена — `mascots.*` общего словаря). */
const PERSONAS = ['aya', 'rei', 'yuki', 'kai'] as const;
type Persona = (typeof PERSONAS)[number];

/** Чат с маскотом: смена маскота заново «печатает» ответ на тот же вопрос. */
export function MascotDemo() {
  const { t } = useTranslation('site');
  const [persona, setPersona] = useState<Persona>('aya');
  const { shown, typing } = useTypeOut(t(`landing.features.mascot.personas.${persona}.answer`));
  return (
    <div className={styles.stack}>
      <Select
        label={t('landing.features.mascot.persona')}
        value={persona}
        onValueChange={(v) => setPersona(v as Persona)}
        options={PERSONAS.map((value) => ({ value, label: t(`mascots.${value}.name`, { ns: 'common' }) }))}
      />
      <p className={`${styles.msg} ${styles.me}`}>{t('landing.features.mascot.question')}</p>
      <p className={`${styles.msg} ${styles.bot}`} aria-live="polite" aria-busy={typing}>
        <small>{t(`mascots.${persona}.name`, { ns: 'common' })}</small>
        <span>{shown}</span>
        {typing && <i className={styles.caret} aria-hidden="true" />}
      </p>
    </div>
  );
}
