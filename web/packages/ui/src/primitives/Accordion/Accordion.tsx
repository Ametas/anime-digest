import * as RadixAccordion from '@radix-ui/react-accordion';
import { ChevronDown } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import styles from './Accordion.module.css';

export const Accordion = RadixAccordion.Root;

export interface AccordionItemProps extends Omit<ComponentProps<typeof RadixAccordion.Item>, 'title'> {
  title: ReactNode;
}

/** Раскрывающийся пункт: состояние, клавиатуру и aria даёт Radix. */
export function AccordionItem({ title, children, ...rest }: AccordionItemProps) {
  return (
    <RadixAccordion.Item className={styles.item} {...rest}>
      <RadixAccordion.Header className={styles.header}>
        <RadixAccordion.Trigger className={styles.trigger}>
          {title}
          <ChevronDown aria-hidden="true" size={18} className={styles.chev} />
        </RadixAccordion.Trigger>
      </RadixAccordion.Header>
      <RadixAccordion.Content className={styles.content}>
        <div className={styles.body}>{children}</div>
      </RadixAccordion.Content>
    </RadixAccordion.Item>
  );
}
