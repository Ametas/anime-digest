import { useTranslation } from '@anime-hub/i18n';
import { Appear, AutoHeight, Button, Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import { type ComponentType, useState } from 'react';
import { FrameDemo } from './demos/FrameDemo';
import { FriendsDemo } from './demos/FriendsDemo';
import { MascotDemo } from './demos/MascotDemo';
import { RecsDemo } from './demos/RecsDemo';
import { ScheduleDemo } from './demos/ScheduleDemo';
import { scrollToSection } from './hooks';
import { LoginButton } from './LoginButton';
import styles from './Landing.module.css';

const TABS = ['schedule', 'recs', 'mascot', 'frame', 'friends'] as const;
type Tab = (typeof TABS)[number];

const DEMOS: Record<Tab, ComponentType> = { schedule: ScheduleDemo, recs: RecsDemo, mascot: MascotDemo, frame: FrameDemo, friends: FriendsDemo };

/** Возможности вкладками: слева — что это и кнопка, справа — живой пример на примерах из переводов (не данные пользователя). */
export function Features({ still }: { still: boolean }) {
  const { t } = useTranslation('site');
  const [tab, setTab] = useState<Tab>('schedule');
  return (
    <section id="features" className={styles.section} aria-labelledby="landing-features">
      <Appear>
        <h2 id="landing-features" className={styles.h2}>{t('landing.features.title')}</h2>
      </Appear>
      <Tabs value={tab} onValueChange={(v) => setTab(v as Tab)}>
        <Appear delay={60} className={styles.tabs}>
          <TabsList aria-label={t('landing.features.label')}>
            {TABS.map((k) => <TabsTrigger key={k} value={k}>{t(`landing.features.${k}.tab`)}</TabsTrigger>)}
          </TabsList>
        </Appear>
        {/* высота панели плавно следует за вкладкой: смена вкладки не дёргает страницу */}
        <AutoHeight>
        {TABS.map((k) => {
          const Demo = DEMOS[k];
          const points = t(`landing.features.${k}.points`, { returnObjects: true }) as string[];
          return (
            <TabsContent key={k} value={k} className={styles.feat}>
              <div className={styles.featCopy}>
                <h3 className={styles.h3}>{t(`landing.features.${k}.title`)}</h3>
                <p className={styles.muted}>{t(`landing.features.${k}.text`)}</p>
                <ul className={styles.points}>{points.map((p) => <li key={p}>{p}</li>)}</ul>
                <div className={styles.featAct}>
                  {k === 'mascot'
                    ? <Button size="sm" onClick={() => scrollToSection('plans', still)}>{t('landing.features.mascot.cta')}</Button>
                    : <LoginButton variant="outline" size="sm">{t(`landing.features.${k}.cta`)}</LoginButton>}
                </div>
              </div>
              <div className={styles.featDemo}><Demo /></div>
            </TabsContent>
          );
        })}
        </AutoHeight>
      </Tabs>
    </section>
  );
}
