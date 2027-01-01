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

function BackDemo() {
  const [open, setOpen] = useState(false);
  const [second, setSecond] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть тайтл</Button>
      <Sheet open={open} onOpenChange={setOpen} title={second ? 'Манга' : 'Аниме'} closeLabel="Закрыть" backLabel="Назад" onBack={second ? () => setSecond(false) : undefined}>
        {second ? 'Открыто из аниме' : <Button onClick={() => setSecond(true)}>Перейти к манге</Button>}
      </Sheet>
    </>
  );
}

/** Переход внутри шторки: рядом с «закрыть» появляется стрелка назад. */
export const Back: StoryObj = { render: () => <BackDemo /> };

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

function DockDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть меню</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Меню" closeLabel="Закрыть" variant="dock" hint="Меню открывается и свайпом вверх" footer={<Button size="sm">Главная</Button>}>
        <p>Остальные разделы</p>
      </Sheet>
    </>
  );
}

/** Панель, выросшая из нижнего меню; закрывается и свайпом вниз. */
export const Dock: StoryObj = { render: () => <DockDemo /> };

function CenterDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть окно</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Окно" closeLabel="Закрыть" variant="center" actions={<Button size="sm">РУ</Button>} footer={<Button variant="fill" onClick={() => setOpen(false)}>Готово</Button>}>
        <p>На телефоне прижато к низу, на широком экране по центру</p>
      </Sheet>
    </>
  );
}

/** Окно-диалог по содержимому, с кнопками в шапке. */
export const Center: StoryObj = { render: () => <CenterDemo /> };

export const Narrow: StoryObj = { render: () => <NarrowDemo /> };
