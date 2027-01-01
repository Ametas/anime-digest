import clsx from 'clsx';
import { type HTMLAttributes, type ReactNode, useId } from 'react';
import { useRise } from '../../hooks/useRise';
import { ChevronRightIcon } from '../../icons';
import { Button } from '../Button';
import { useGrouped } from './grouped';
import styles from './SettingRow.module.css';

export interface SettingRowProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  /** Пояснение под названием. */
  hint?: ReactNode;
  /** Что идёт после названия в той же строке (метка тарифа). */
  badge?: ReactNode;
  /** Значок или аватар слева. */
  icon?: ReactNode;
  /** Текущее значение справа мелким текстом: его меняют не здесь. */
  value?: ReactNode;
  /** Строка открывает экран или шторку: нажимается целиком, справа стрелка. */
  onOpen?: () => void;
  /** Строка выполняет действие (выход): нажимается целиком, без стрелки. */
  onRun?: () => void;
  /** Действие строки идёт. */
  busy?: boolean;
  /** Опасное действие: название красное. */
  tone?: 'danger';
  /** Орган управления справа (переключатель, кнопка, выбор). Доступное имя ему задаёт вызывающий. */
  children?: ReactNode;
}

/**
 * Строка настроек: название и пояснение слева, орган управления справа. Одна на все экраны настроек. Сама по себе — с линией сверху;
 * внутри `SettingGroup` поля и линии задаёт карточка, а заголовок строки на уровень ниже заголовка группы.
 */
export function SettingRow({ title, hint, badge, icon, value, onOpen, onRun, busy, tone, className, children, ...rest }: SettingRowProps) {
  const rise = useRise();
  const grouped = useGrouped();
  const hintId = useId();
  const press = onOpen ?? onRun;
  const Title = grouped ? 'h4' : 'h3';
  return (
    <section {...(grouped ? {} : rise)} className={clsx(styles.row, grouped && styles.grouped, press && styles.press, className)} {...rest}>
      {icon && <span className={styles.icon}>{icon}</span>}
      <div className={styles.text}>
        <Title className={clsx(styles.title, tone && styles[tone])}>
          {press ? <Button variant="row" loading={busy} aria-describedby={hint ? hintId : undefined} onClick={press}>{title}</Button> : title}
          {badge}
        </Title>
        {hint && <div id={hintId} className={styles.hint}>{hint}</div>}
      </div>
      {value && <span className={styles.value}>{value}</span>}
      {children && <div className={styles.control}>{children}</div>}
      {onOpen && <span className={styles.arrow}><ChevronRightIcon /></span>}
    </section>
  );
}
