import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { FormGrid } from './FormGrid';

describe('FormGrid', () => {
  it('поля внутри формы, кнопки — отдельным блоком после полей', () => {
    render(
      <FormGrid aria-label="Форма" actions={<button type="submit">Сохранить</button>}>
        <input aria-label="Поле" />
      </FormGrid>,
    );
    const form = screen.getByRole('form', { name: 'Форма' });
    const field = screen.getByLabelText('Поле');
    const button = screen.getByRole('button', { name: 'Сохранить' });
    expect(form.contains(field) && form.contains(button)).toBe(true);
    expect(field.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(button.parentElement).not.toBe(form);
  });

  it('без кнопок блока действий нет', () => {
    const { container } = render(<FormGrid><input aria-label="Поле" /></FormGrid>);
    expect(container.querySelector('form')?.children).toHaveLength(1);
  });

  it('содержимое под полями стоит между полями и кнопками', () => {
    render(<FormGrid below={<p>Пояснение</p>} actions={<button type="submit">Сохранить</button>}><input aria-label="Поле" /></FormGrid>);
    const below = screen.getByText('Пояснение');
    expect(screen.getByLabelText('Поле').compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(below.compareDocumentPosition(screen.getByRole('button')) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
