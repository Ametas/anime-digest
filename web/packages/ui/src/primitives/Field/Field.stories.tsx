import type { Meta, StoryObj } from '@storybook/react-vite';
import { Field } from './Field';

const meta = { title: 'Field', component: Field, args: { label: 'Ник на Shikimori', placeholder: 'nickname' } } satisfies Meta<typeof Field>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const HiddenLabel: Story = { args: { hideLabel: true } };
export const WithError: Story = { args: { error: 'Такого пользователя нет' } };
export const Multiline: Story = { args: { multiline: true, label: 'Запрос', placeholder: 'Что посмотреть вечером?', rows: 4 } };
export const AutoGrow: Story = { args: { multiline: true, autoGrow: true, label: 'Сообщение', hideLabel: true, placeholder: 'Растёт по тексту, без ручного ресайза' } };
export const Bare: Story = { args: { multiline: true, autoGrow: true, bare: true, label: 'Сообщение', hideLabel: true, placeholder: 'Рамку рисует блок вокруг' } };
