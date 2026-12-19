import { prefersReducedMotion } from '../look/hooks';
import { Backdrop } from './Backdrop';
import { Features } from './Features';
import { Hero } from './Hero';
import { Popular } from './Popular';
import { FaqBlock, FinalBlock, ImportBlock, PlansBlock } from './Sections';
import { TelegramDemo } from './TelegramDemo';
import styles from './Landing.module.css';

/**
 * Гостевая главная: что это за сайт, живые примеры возможностей, популярное из каталога, тарифы и вход через Telegram. Данные — только
 * публичные ручки (`/v1/public/*`), примеры в демо — из переводов. Модуль грузится отдельным куском и только гостю.
 */
export function GuestHome() {
  const still = prefersReducedMotion();
  return (
    <main className={styles.landing} data-wide>
      <Backdrop still={still} />
      <Hero still={still} />
      <Popular />
      <Features still={still} />
      <TelegramDemo />
      <ImportBlock />
      <PlansBlock />
      <FaqBlock />
      <FinalBlock />
    </main>
  );
}
