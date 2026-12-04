import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { resources } from './app/resources';
import { routes } from './app/routes';

void mountApp({ resources, routes });
