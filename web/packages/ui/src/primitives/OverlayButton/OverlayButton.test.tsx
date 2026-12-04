import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { OverlayButton } from './OverlayButton';

describe('OverlayButton', () => {
  it('кнопка с именем и обработчиком', async () => {
    const onClick = vi.fn();
    render(<OverlayButton aria-label="Магическая битва" onClick={onClick} />);
    await userEvent.click(screen.getByRole('button', { name: 'Магическая битва' }));
    expect(onClick).toHaveBeenCalledOnce();
  });
});
