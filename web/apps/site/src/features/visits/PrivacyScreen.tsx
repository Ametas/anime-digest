import { useTranslation } from '@anime-hub/i18n';
import { Panel, SettingRow, Switch } from '@anime-hub/ui';
import styles from './PrivacyScreen.module.css';
import { SupportRow } from './SupportRow';
import { useChoice, useChoose } from './useChoice';

interface Block {
  title: string;
  items: string[];
}

/** Что сайт хранит и как от этого отказаться. Срок хранения приходит из API. */
export function PrivacyScreen() {
  const { t } = useTranslation('site');
  const choice = useChoice();
  const choose = useChoose();
  const blocks = t('visits.privacy.blocks', { returnObjects: true, count: choice.data?.keep_days ?? 0 }) as Block[];
  // пока ответ на переключение не пришёл, показываем выбранное
  const counted = choose.isPending ? choose.variables : (choice.data?.counted ?? false);
  return (
    <div className={styles.screen}>
      <SettingRow title={t('visits.privacy.switch')} hint={t('visits.privacy.switchHint')}>
        <Switch aria-label={t('visits.privacy.switch')} checked={counted} disabled={!choice.data || choose.isPending} onCheckedChange={(on) => choose.mutate(on)} />
      </SettingRow>
      {(choice.isError || choose.isError) && <p role="alert">{t('visits.error')}</p>}
      {choice.data && blocks.map((block) => (
        <Panel key={block.title} title={block.title}>
          <ul className={styles.list}>{block.items.map((item) => <li key={item}>{item}</li>)}</ul>
        </Panel>
      ))}
      <SupportRow hint={t('visits.privacy.supportHint')} />
    </div>
  );
}
