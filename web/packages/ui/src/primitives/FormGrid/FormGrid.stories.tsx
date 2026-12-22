import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Field } from '../Field';
import { FormGrid } from './FormGrid';

const meta = { title: 'FormGrid', component: FormGrid } satisfies Meta<typeof FormGrid>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Четыре поля в сетке и кнопка отдельной строкой. */
export const Default: Story = {
  render: () => (
    <FormGrid actions={<Button type="submit" variant="fill">Закрепить</Button>}>
      <Field label="ID тайтла каталога" />
      <Field label="Источник (код)" />
      <Field label="ID у источника" />
      <Field label="Заметка (необязательно)" />
    </FormGrid>
  ),
};

/** Длинное поле и пояснение под сеткой на всю ширину. */
export const WithBelow: Story = {
  render: () => (
    <FormGrid actions={<Button type="submit" variant="fill">Сохранить</Button>} below={<Field multiline label="Список" />}>
      <Field label="Название" />
      <Field label="Адрес" />
    </FormGrid>
  ),
};
