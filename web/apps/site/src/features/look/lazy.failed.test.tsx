import { render, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Festive, fireConfetti, Garland } from './lazy';

// кусок праздничного оформления не загрузился (сеть, устаревший адрес после выкладки): страница обязана жить дальше
vi.mock('@anime-hub/ui/festive', () => {
  throw new Error('chunk failed');
});

describe('сбой загрузки праздничного куска', () => {
  it('декор молча не показывается, остальной экран на месте', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const { container, getByText } = render(
      <div>
        <p>экран</p>
        <Festive><Garland /></Festive>
      </div>,
    );
    await waitFor(() => expect(container.querySelector('svg')).toBeNull());
    expect(getByText('экран')).toBeTruthy();
  });

  it('конфетти при сбое пропускается без ошибки', async () => {
    await expect(fireConfetti()).resolves.toBeUndefined();
  });
});
