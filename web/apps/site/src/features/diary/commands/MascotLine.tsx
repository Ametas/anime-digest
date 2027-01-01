import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { useSyncExternalStore } from 'react';
import { MascotSign } from '../../look';
import type { Reason } from './reaction';
import type { Session } from './session';
import styles from './Commands.module.css';

/** Реплика маскота дня рядом с тем, к чему относится. Место под объявление скринридеру есть всегда, видно его только с репликой. */
export function MascotLine({ when, session: { reaction }, mascot }: { when: Reason; session: Session; mascot: components['schemas']['Mascot'] }) {
  const { t } = useTranslation('common');
  const reason = useSyncExternalStore(reaction.subscribe, reaction.snapshot);
  return (
    <div aria-live="polite" className={styles.reaction}>
      {reason === when && <><MascotSign id={mascot} compact /><p>{t(`mascots.${mascot}.diaryCommands.${when}`)}</p></>}
    </div>
  );
}
