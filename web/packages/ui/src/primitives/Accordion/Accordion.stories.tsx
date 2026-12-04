import type { Meta, StoryObj } from '@storybook/react-vite';
import { Accordion, AccordionItem } from './Accordion';

const meta = { title: 'Accordion', component: Accordion } satisfies Meta<typeof Accordion>;
export default meta;

export const Basic: StoryObj = {
  render: () => (
    <Accordion type="single" collapsible>
      <AccordionItem value="a" title="Как считаются лимиты?">Лимиты приходят из API.</AccordionItem>
      <AccordionItem value="b" title="Что даёт Pro?">Больше мест и уведомления по времени.</AccordionItem>
    </Accordion>
  ),
};
