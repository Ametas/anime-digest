import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { Accordion, AccordionItem } from './Accordion';

describe('Accordion', () => {
  it('пункт раскрывается кнопкой и сообщает aria-expanded', async () => {
    render(
      <Accordion type="single" collapsible>
        <AccordionItem value="a" title="Как оплатить?">Через бота.</AccordionItem>
      </Accordion>,
    );
    const btn = screen.getByRole('button', { name: 'Как оплатить?' });
    expect(btn).toHaveAttribute('aria-expanded', 'false');
    await userEvent.click(btn);
    expect(btn).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByText('Через бота.')).toBeVisible();
  });
});
