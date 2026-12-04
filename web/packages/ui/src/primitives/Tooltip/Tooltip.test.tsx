import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { Tooltip, TooltipProvider } from './Tooltip';

describe('Tooltip', () => {
  it('показывает подсказку при фокусе с клавиатуры', async () => {
    render(
      <TooltipProvider delayDuration={0}>
        <Tooltip content="Настройки"><button type="button">⚙</button></Tooltip>
      </TooltipProvider>,
    );
    await userEvent.tab();
    expect((await screen.findAllByText('Настройки'))[0]).toBeInTheDocument();
  });
});
