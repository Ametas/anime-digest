import type { StorybookConfig } from '@storybook/react-vite';

// Витрина дизайн-системы: единственное место, где компоненты смотрят отдельно от приложений.
const config: StorybookConfig = {
  stories: ['../src/**/*.stories.tsx'],
  framework: '@storybook/react-vite',
  core: { disableTelemetry: true },
};

export default config;
