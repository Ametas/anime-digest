import * as Collapsible from '@radix-ui/react-collapsible';
import { type ReactNode, useEffect, useEffectEvent } from 'react';
import styles from './Reveal.module.css';

export interface RevealProps {
  open: boolean;
  /** Что раскрывается. Остаётся в дереве, пока идёт анимация закрытия. */
  children: ReactNode;
  /** Содержимое убрано из дерева: анимация закрытия закончилась (чтобы вызывающий мог убрать и обёртку). */
  onExited?: () => void;
  className?: string;
}

/** Сообщает, что содержимое размонтировано: Radix делает это после анимации закрытия. */
function Exited({ onExited }: { onExited?: () => void }) {
  const notify = useEffectEvent(() => onExited?.());
  useEffect(() => () => notify(), []);
  return null;
}

/** Блок, который выезжает по высоте и сворачивается обратно. Монтирование и размонтирование после анимации ведёт Radix; кнопка-открывалка у вызывающего (`aria-expanded`). */
export function Reveal({ open, children, onExited, className }: RevealProps) {
  return (
    <Collapsible.Root open={open}>
      <Collapsible.Content className={className ? `${styles.content} ${className}` : styles.content}>
        <Exited onExited={onExited} />
        {children}
      </Collapsible.Content>
    </Collapsible.Root>
  );
}
