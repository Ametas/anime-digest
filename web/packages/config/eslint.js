// Общая конфигурация ESLint веб-клиента (docs/web-design.md, §2–§3).
// Границы пакетов и приложений, запрет сырых нативных элементов вне packages/ui, запрет строк в JSX.
import js from '@eslint/js';
import tseslint from 'typescript-eslint';
import react from 'eslint-plugin-react';
import hooks from 'eslint-plugin-react-hooks';
import a11y from 'eslint-plugin-jsx-a11y';
import boundaries from 'eslint-plugin-boundaries';
import i18next from 'eslint-plugin-i18next';
import globals from 'globals';

/** Нативные элементы, поведение которых уже живёт в компонентах packages/ui. */
const RAW_ELEMENTS = ['button', 'input', 'select', 'textarea', 'dialog', 'details', 'summary', 'table', 'a'];

/** Внутрь фичи — только через её index: файлы фичи снаружи не импортируем. Импорты внутри фичи относительные и под шаблон не попадают. */
const FEATURE_INTERNALS = {
  group: ['**/features/*/*', '!**/features/*/index', '!**/features/*/index.ts', '!**/features/*/index.tsx'],
  message: 'features общаются через index.ts (docs/web-design.md, §2)',
};

/** Элементы, которыми чужой код попадает на страницу или во фрейм: запрещены везде, включая packages/ui. */
const INJECTION_ELEMENTS = ['iframe', 'object', 'embed', 'script', 'base'];
const forbidInjection = INJECTION_ELEMENTS.map((element) => ({ element, message: `<${element}> запрещён: он подгружает чужой код или меняет разбор адресов (docs/web-design.md, §6.5)` }));

/** XSS-сторожа: вставка разметки и выполнение строк как кода. Исключений нет: нужен HTML — расширяйте компонент ui с экранированием. */
const XSS_SYNTAX = [
  { selector: "AssignmentExpression[left.property.name=/^(innerHTML|outerHTML)$/]", message: 'Запись в innerHTML/outerHTML запрещена: текст выводим через JSX, он экранируется (docs/web-design.md, §6.5)' },
  { selector: "CallExpression[callee.property.name='insertAdjacentHTML']", message: 'insertAdjacentHTML запрещён: вставка разметки из строки (docs/web-design.md, §6.5)' },
  { selector: "CallExpression[callee.object.name='document'][callee.property.name=/^(write|writeln)$/]", message: 'document.write запрещён (docs/web-design.md, §6.5)' },
  { selector: "CallExpression[callee.property.name='createContextualFragment']", message: 'createContextualFragment запрещён: вставка разметки из строки (docs/web-design.md, §6.5)' },
  { selector: "NewExpression[callee.name='DOMParser']", message: 'DOMParser на данных запрещён: разбор чужой разметки (docs/web-design.md, §6.5)' },
  { selector: "CallExpression[callee.property.name='addEventListener'][arguments.0.value='message']", message: 'Обработчик message без проверки origin опасен: согласуйте и добавьте исключение с проверкой event.origin' },
];

const noPkgImports = (why) => ({
  'no-restricted-imports': ['error', { patterns: [{ group: ['@anime-hub/*'], message: why }] }],
});

export default tseslint.config(
  { ignores: ['**/dist/**', '**/node_modules/**', '**/storybook-static/**', '**/*.gen.ts', '**/*.gen.tsx'] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  // Скрипты и конфиги работают в Node.
  { files: ['**/*.{js,mjs,cjs}'], languageOptions: { globals: { ...globals.node } } },
  {
    files: ['**/*.{ts,tsx}'],
    languageOptions: { globals: { ...globals.browser } },
    plugins: { react, 'react-hooks': hooks, 'jsx-a11y': a11y, i18next },
    settings: { react: { version: '19.3' } },
    rules: {
      ...react.configs.flat.recommended.rules,
      ...react.configs.flat['jsx-runtime'].rules,
      ...hooks.configs.recommended.rules,
      ...a11y.flatConfigs.recommended.rules,
      'react/no-danger': 'error',
      'react/no-danger-with-children': 'error',
      'react/jsx-no-target-blank': 'error',
      'react/jsx-no-script-url': 'error',
      // Выполнение строк как кода и адреса `javascript:`.
      'no-eval': 'error',
      'no-implied-eval': 'off',
      '@typescript-eslint/no-implied-eval': 'off',
      'no-new-func': 'error',
      'no-script-url': 'error',
      'no-restricted-syntax': ['error', ...XSS_SYNTAX],
      'react/prop-types': 'off',
      // Строки интерфейса только через i18n: ни текста в JSX, ни aria-label/placeholder/title/alt.
      'i18next/no-literal-string': ['error', { mode: 'jsx-text-only', 'jsx-attributes': { include: ['aria-label', 'placeholder', 'title', 'alt'] } }],
      // Свой диалог, переключатель, вкладки из div: роль вручную только внутри packages/ui (там отдельное исключение ниже).
      'jsx-a11y/no-static-element-interactions': 'error',
      'jsx-a11y/click-events-have-key-events': 'error',
    },
  },
  // Приложения: сырые нативные элементы запрещены, берём компоненты ui.
  {
    files: ['apps/*/src/**/*.{ts,tsx}'],
    rules: {
      'react/forbid-elements': ['error', {
        forbid: [
          ...RAW_ELEMENTS.map((element) => ({ element, message: `<${element}> разрешён только внутри packages/ui: используйте компонент ui или расширьте его (docs/web-design.md, §3)` })),
          ...forbidInjection,
        ],
      }],
    },
  },
  // Единственное исключение — изолированный iframe видеоплеера дневника.
  {
    files: ['apps/site/src/features/diary/VibixPlayer.tsx'],
    rules: {
      'react/forbid-elements': ['error', { forbid: [...RAW_ELEMENTS, ...forbidInjection.filter(({ element }) => element !== 'iframe')] }],
    },
  },
  // Сайт не видит админских типов и приложений друг друга.
  {
    files: ['apps/site/**/*.{ts,tsx}'],
    rules: { 'no-restricted-imports': ['error', { patterns: [
      { group: ['@anime-hub/api/admin'], message: 'Админский клиент нельзя тянуть в бандл сайта (§6.2)' },
      { group: ['@anime-hub/admin'], message: 'Приложения не импортируют друг друга' },
      FEATURE_INTERNALS,
    ] }] },
  },
  {
    files: ['apps/admin/**/*.{ts,tsx}'],
    rules: { 'no-restricted-imports': ['error', { patterns: [
      { group: ['@anime-hub/site'], message: 'Приложения не импортируют друг друга' },
      FEATURE_INTERNALS,
    ] }] },
  },
  // Пакеты-основания не знают друг о друге: ui про API и домен, domain про React.
  { files: ['packages/ui/**/*.{ts,tsx}'], rules: noPkgImports('packages/ui не знает про API, домен и приложения: данные приходят пропсами, тексты — пропсами') },
  { files: ['packages/{domain,api,i18n}/**/*.{ts,tsx}'], rules: noPkgImports('Пакеты-основания не зависят друг от друга') },
  {
    files: ['packages/domain/**/*.{ts,tsx}'],
    rules: { 'no-restricted-imports': ['error', { patterns: [
      { group: ['@anime-hub/*'], message: 'domain не зависит от других пакетов' },
      { group: ['react', 'react-dom', 'react-dom/*'], message: 'domain — чистая логика без React' },
    ] }] },
  },
  // Слои внутри приложения: pages собирают features; features не знают про pages и app (вход в фичу — только через index, см. FEATURE_INTERNALS).
  {
    files: ['apps/*/src/**/*.{ts,tsx}'],
    plugins: { boundaries },
    settings: {
      // Без расширений .ts/.tsx плагин не резолвит относительные импорты и слои не проверяются.
      'import/resolver': { node: { extensions: ['.ts', '.tsx', '.js', '.mjs'] } },
      'boundaries/elements': [
        { type: 'app', pattern: 'apps/*/src/app' },
        { type: 'page', pattern: 'apps/*/src/pages/*' },
        { type: 'feature', pattern: 'apps/*/src/features/*', capture: ['name'] },
      ],
    },
    rules: {
      'boundaries/dependencies': ['error', {
        default: 'allow',
        policies: [
          { from: { element: { type: 'feature' } }, disallow: { to: { element: { types: ['page', 'app'] } } }, message: 'features не зависят от pages и app' },
          { from: { element: { type: 'page' } }, disallow: { to: { element: { type: 'app' } } }, message: 'pages не зависят от app' },
        ],
      }],
    },
  },
  // packages/ui: нативные элементы и роли разрешены, тесты и сторис не проверяем на строки.
  {
    files: ['packages/ui/**/*.{ts,tsx}'],
    rules: {
      'jsx-a11y/no-static-element-interactions': 'error',
      'react/forbid-elements': ['error', { forbid: forbidInjection }],
    },
  },
  {
    files: ['**/*.{test,spec,stories}.{ts,tsx}', '**/test/**', '**/*.config.{ts,js}'],
    rules: { 'i18next/no-literal-string': 'off' },
  },
  // Тесты и витрина ExternalLink и Cover нарочно подают враждебные адреса (`javascript:`): это данные проверки, а не код. Во всех остальных файлах правило включено.
  {
    files: ['packages/ui/src/primitives/{ExternalLink,Cover}/*.{test,stories}.tsx'],
    rules: { 'no-script-url': 'off' },
  },
);
