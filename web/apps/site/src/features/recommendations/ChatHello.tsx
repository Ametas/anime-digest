import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards, useTypeOut } from '@anime-hub/ui';
import { MascotSign } from '../look';
import type { Persona } from './model';
import styles from './ChatHello.module.css';

interface Props {
  personas: readonly Persona[];
  current: Persona;
  onPersona: (persona: Persona) => void;
  /** Готовый вопрос отправляется сразу. */
  onStart: (question: string) => void;
  disabled: boolean;
  /** Разговор начался: блок уходит, поверх него уже лента. */
  leaving: boolean;
}

/**
 * Приветствие печатается, но место под него занято сразу: невидимый остаток держит строки, а невидимые приветствия коллег — высоту самого длинного.
 * Поэтому при смене маскота ничего под ним не прыгает. Скринридер читает текст целиком.
 */
function Greeting({ personas, current }: Pick<Props, 'personas' | 'current'>) {
  const { t } = useTranslation('common');
  const hello = (p: Persona) => t(`mascots.${p}.hello`);
  const { shown, typing } = useTypeOut(hello(current), { by: 'word' });
  return (
    <div className={styles.greeting}>
      <div key={current} className={styles.face}><MascotSign id={current} size="lg" /></div>
      <div className={styles.words}>
        {personas.filter((p) => p !== current).map((p) => <p key={p} className={styles.ghost} aria-hidden="true">{hello(p)}</p>)}
        <p>
          {typing ? (
            <>
              <span className={styles.sr}>{hello(current)}</span>
              <span aria-hidden="true">{shown}<span className={styles.ghost}>{hello(current).slice(shown.length)}</span></span>
            </>
          ) : hello(current)}
        </p>
      </div>
    </div>
  );
}

/** Начало разговора: маскот здоровается сам, рядом его коллеги и несколько готовых вопросов, чтобы не смотреть в пустое поле. */
export function ChatHello({ personas, current, onPersona, onStart, disabled, leaving }: Props) {
  const { t } = useTranslation('site');
  const starters = t('recommendations.ai.starters', { returnObjects: true }) as string[];
  return (
    <div className={styles.hello} data-leaving={leaving || undefined} inert={leaving}>
      <Greeting personas={personas} current={current} />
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
