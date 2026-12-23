import { Button } from '@anime-hub/ui';
import { type ComponentProps, useState } from 'react';

type Props = Pick<ComponentProps<typeof Button>, 'size' | 'variant' | 'loading' | 'disabled'> & {
  /** Подпись до первого нажатия и после него. */
  labels: readonly [ask: string, sure: string];
  /** Полные подписи для скринридера, если на экране таких кнопок несколько. */
  names?: readonly [ask: string, sure: string];
  /** Подтверждать не нужно: действие срабатывает сразу. */
  skip?: boolean;
  onConfirm: () => void;
};

/** Кнопка с подтверждением вторым нажатием: для действий, которые не отменить. Ушёл фокус — вопрос снят. */
export function SureButton({ labels, names = labels, skip = false, variant, onConfirm, ...rest }: Props) {
  const [sure, setSure] = useState(false);
  const step = sure ? 1 : 0;
  return (
    <Button {...rest} type="button" variant={sure ? 'danger' : variant} aria-label={names[step]} onBlur={() => setSure(false)}
      onClick={() => {
        if (!skip && !sure) return setSure(true);
        setSure(false);
        onConfirm();
      }}>
      {labels[step]}
    </Button>
  );
}
