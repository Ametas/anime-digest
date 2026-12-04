import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { Field } from './Field';

describe('Field', () => {
  it('подпись связана с полем, ошибка объявляется', async () => {
    const { rerender } = render(<Field label="Поиск" />);
    await userEvent.type(screen.getByRole('textbox', { name: 'Поиск' }), 'бебоп');
    expect(screen.getByRole('textbox', { name: 'Поиск' })).toHaveValue('бебоп');
    rerender(<Field label="Поиск" error="Слишком коротко" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Слишком коротко');
    expect(screen.getByRole('textbox')).toHaveAccessibleDescription('Слишком коротко');
  });
});
