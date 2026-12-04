import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { SwitchField } from './SwitchField';

describe('SwitchField', () => {
  it('подпись даёт имя переключателю и переключает по клику; пояснение читается как описание', async () => {
    const onChange = vi.fn();
    render(<SwitchField label="По франшизам" hint="Сезоны одной франшизы — одной строкой" onCheckedChange={onChange} />);
    const sw = screen.getByRole('switch', { name: 'По франшизам' });
    expect(sw).toHaveAccessibleDescription('Сезоны одной франшизы — одной строкой');
    await userEvent.click(screen.getByText('По франшизам'));
    expect(onChange).toHaveBeenLastCalledWith(true);
  });
});
