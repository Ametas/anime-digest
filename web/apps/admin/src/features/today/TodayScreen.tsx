import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Panel } from '@anime-hub/ui';
import { Screen } from '../../shared/Screen';
import { AllNumbers } from '../overview';
import { Attention } from './Attention';
import { ChannelDay } from './ChannelDay';
import styles from './Today.module.css';
import { Service, WeekNumbers } from './Week';

/** «Сегодня»: что ждёт решения, что выходит в каналах, как прошла неделя и всё ли работает. Остальные числа — под спойлером. */
export function TodayScreen() {
  const { t } = useTranslation('admin');
  const { weekdayDate } = useFormat();
  return (
    <Screen actions={weekdayDate(new Date())}>
      <div className={styles.top}>
        <Attention />
        <div className={styles.channels}><ChannelDay channel="anime" /><ChannelDay channel="manga" /></div>
      </div>
      <h2 className={styles.title}>{t('today.numbers.title')}</h2>
      <WeekNumbers />
      <Service />
      <Panel>
        <Accordion type="single" collapsible>
          <AccordionItem value="all" title={t('today.all')}><AllNumbers /></AccordionItem>
        </Accordion>
      </Panel>
    </Screen>
  );
}
