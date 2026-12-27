import { useTranslation } from '@anime-hub/i18n';
import { LoginStage } from '@anime-hub/shell';
import { Panel } from '@anime-hub/ui';
import { LoginForm } from '../../features/login';
import { Festive, LogoDeco, LookEffects, useLookState } from '../../features/look';

/** Страница входа: вид и анимации приложения (тема, сезонные эффекты, праздничное оформление) без сессии, карточка с виджетом Telegram. */
export function LoginPage() {
  const { t } = useTranslation('site');
  const { fest } = useLookState({ guest: true });
  const phrases = ['one', 'two', 'three', 'four'].map((k) => t(`login.phrase.${k}`));
  return (
    <>
      <LookEffects guest />
      <LoginStage
        title={t('title')}
        lead={t('login.lead')}
        chips={[t('login.chips.diary'), t('login.chips.schedule'), t('login.chips.friends')]}
        typed={{ prefix: t('login.typedPrefix'), words: phrases }}
        mark={<Festive>{fest && <LogoDeco pro={false} fest />}</Festive>}
      >
        <Panel title={t('login.title')} aside={t('login.hint')}>
          <LoginForm />
        </Panel>
      </LoginStage>
    </>
  );
}
