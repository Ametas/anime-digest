import { Compare } from './Compare';
import { Faq } from './Faq';
import { LimitsPanel } from './LimitsPanel';
import { PlanHero } from './PlanHero';
import styles from './Plan.module.css';

/** Страница тарифа как в демо: «Ваш тариф», «Мои лимиты» и «Вопросы», сравнение таблицей. Платёжных кнопок нет: счета отложены, Stars остаются в боте. */
export function TariffScreen() {
  return (
    <div className={styles.screen}>
      <PlanHero />
      <div className={styles.two}>
        <LimitsPanel />
        <Faq />
      </div>
      <Compare />
    </div>
  );
}
