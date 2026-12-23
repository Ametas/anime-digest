import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Button } from '../Button';
import { Sheet } from './Sheet';

const meta = { title: 'Sheet', component: Sheet } satisfies Meta<typeof Sheet>;
export default meta;

function SheetDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть шторку</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Фильтры" description="Выберите, что показывать" closeLabel="Закрыть">
        Содержимое шторки
      </Sheet>
    </>
  );
}

export const Basic: StoryObj = { render: () => <SheetDemo /> };

function HeroDemo({ variant = 'hero', size = 'default' }: { variant?: 'hero' | 'popup'; size?: 'cinema' | 'default' }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть карточку</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Данданн" closeLabel="Закрыть" variant={variant} size={size}>
        <p>Обложка и содержимое карточки</p>
      </Sheet>
    </>
  );
}

export const Hero: StoryObj = { render: () => <HeroDemo /> };

export const Cinema: StoryObj = { render: () => <HeroDemo variant="popup" size="cinema" /> };

export const Popup: StoryObj = { render: () => <HeroDemo variant="popup" /> };

function NarrowDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть настройки</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Настройки" closeLabel="Закрыть" size="narrow" footer={<Button variant="fill" onClick={() => setOpen(false)}>Готово</Button>}>
        <p>Узкая шторка для форм и настроек, внизу полоса с главным действием</p>
      </Sheet>
    </>
  );
}

export const Narrow: StoryObj = { render: () => <NarrowDemo /> };
