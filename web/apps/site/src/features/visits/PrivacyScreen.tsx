import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { CountingRow } from './CountingRow';
import styles from './PrivacyScreen.module.css';
import { SupportRow } from './SupportRow';
import { useChoice } from './useChoice';

interface Block {
  title: string;
  items: string[];
}

/** Что сайт хранит и как от этого отказаться. Срок хранения приходит из API. */
export function PrivacyScreen() {
  const { t } = useTranslation('site');
  const choice = useChoice();
  const blocks = t('visits.privacy.blocks', { returnObjects: true, count: choice.data?.keep_days ?? 0 }) as Block[];
  return (
    <div className={styles.screen}>
      <CountingRow />
      {choice.data && blocks.map((block) => (
        <Panel key={block.title} title={block.title}>
          <ul className={styles.list}>{block.items.map((item) => <li key={item}>{item}</li>)}</ul>
        </Panel>
      ))}
      <SupportRow hint={t('visits.privacy.supportHint')} />
    </div>
  );
}
