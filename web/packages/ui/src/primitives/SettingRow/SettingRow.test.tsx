import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { SettingRow } from './SettingRow';

describe('SettingRow', () => {
  it('название, пояснение и орган управления', () => {
    render(<SettingRow title="По франшизам" hint="Сезоны одной строкой"><button type="button">Включить</button></SettingRow>);
    expect(screen.getByRole('heading', { level: 3, name: 'По франшизам' })).toBeInTheDocument();
    expect(screen.getByText('Сезоны одной строкой')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Включить' })).toBeInTheDocument();
  });

  it('без органа управления правой части нет', () => {
    const { container } = render(<SettingRow title="Тариф" />);
    expect(container.querySelectorAll('section > div')).toHaveLength(1);
  });
});
