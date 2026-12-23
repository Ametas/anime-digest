import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards } from '@anime-hub/ui';
import { MascotSign } from '../look';
import type { Persona } from './model';
import styles from './AiChat.module.css';

interface Props {
  personas: readonly Persona[];
  current: Persona;
  onPersona: (persona: Persona) => void;
  /** Готовый вопрос отправляется сразу. */
  onStart: (question: string) => void;
  disabled: boolean;
}

/** Начало разговора: маскот здоровается сам, рядом его коллеги и несколько готовых вопросов, чтобы не смотреть в пустое поле. */
export function ChatHello({ personas, current, onPersona, onStart, disabled }: Props) {
  const { t } = useTranslation('site');
  const starters = t('recommendations.ai.starters', { returnObjects: true }) as string[];
  return (
    <div className={styles.hello}>
      <div key={current} className={styles.greeting}>
        <MascotSign id={current} size="lg" />
        <p>{t(`mascots.${current}.hello`, { ns: 'common' })}</p>
      </div>
      <ChoiceCards
        aria-label={t('recommendations.ai.personaLabel')}
        value={current}
        onValueChange={onPersona}
        options={personas.map((p) => ({
          value: p,
          label: t(`mascots.${p}.name`, { ns: 'common' }),
          content: <><MascotSign id={p} compact /><span className={styles.about}>{t(`mascots.${p}.about`, { ns: 'common' })}</span></>,
        }))}
      />
      <ul className={styles.starters} aria-label={t('recommendations.ai.startersLabel')}>
        {starters.map((q) => <li key={q}><Button size="sm" disabled={disabled} onClick={() => onStart(q)}>{q}</Button></li>)}
      </ul>
    </div>
  );
}
