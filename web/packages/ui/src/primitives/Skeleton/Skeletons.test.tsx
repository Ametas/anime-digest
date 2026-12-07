import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { SkeletonRows, SkeletonTiles } from './Skeletons';

describe('заглушки загрузки', () => {
  it('плитки: нужное число; с подписью — это статус для скринридера', () => {
    const { container } = render(<SkeletonTiles count={5} compact aria-label="Загружаем" />);
    expect(screen.getByRole('status', { name: 'Загружаем' })).toBeTruthy();
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(10);
  });

  it('строки: нужное число, без подписи роли нет', () => {
    const { container } = render(<SkeletonRows rows={3} />);
    expect(screen.queryByRole('status')).toBeNull();
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
  });
});
