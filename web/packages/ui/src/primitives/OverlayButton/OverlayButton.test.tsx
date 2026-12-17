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

  it('asChild: растягивается переданная ссылка с тем же именем', () => {
    render(<OverlayButton asChild aria-label="Врата Штейна"><a href="/anime/1-steins-gate" aria-label="Врата Штейна" /></OverlayButton>);
    const link = screen.getByRole('link', { name: 'Врата Штейна' });
    expect(link).toHaveAttribute('href', '/anime/1-steins-gate');
    expect(link.className).toMatch(/overlay/);
  });
});
