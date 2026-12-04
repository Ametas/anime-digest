import '@anime-hub/ui/styles.css';
import { bootI18n, commonResources } from '@anime-hub/i18n';
import { createRoot } from 'react-dom/client';
import login from '../locales/ru/login.json';
import { LoginPage } from './app/LoginPage';

async function main() {
  const i18n = await bootI18n({ ru: { ...commonResources.ru, login } });
  createRoot(document.getElementById('root')!).render(<LoginPage i18n={i18n} />);
}

void main();
