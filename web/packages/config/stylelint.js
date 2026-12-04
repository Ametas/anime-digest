// Общая конфигурация stylelint: цвета и радиусы только из токенов (docs/web-design.md, §3).
import { fileURLToPath } from 'node:url';

// pnpm не поднимает зависимости пакета к корню, поэтому расширения и плагины задаём абсолютными путями.
const resolve = (name) => fileURLToPath(import.meta.resolve(name));
const TOKEN_ONLY = ['/color$/', 'fill', 'stroke', 'border-radius', 'box-shadow'];

export default {
  ignoreFiles: ['**/dist/**', '**/storybook-static/**', '**/node_modules/**'],
  extends: [resolve('stylelint-config-standard')],
  plugins: [resolve('stylelint-declaration-strict-value')],
  rules: {
    'scale-unlimited/declaration-strict-value': [TOKEN_ONLY, {
      ignoreKeywords: ['currentColor', 'transparent', 'inherit', 'initial', 'unset', 'none', '0'],
      disableFix: true,
      message: 'Значение берём из токена (var(--…)), а не пишем литералом',
    }],
    // CSS Modules и токены: имена в camelCase и kebab-case допустимы.
    'selector-class-pattern': null,
    'custom-property-pattern': null,
    'keyframes-name-pattern': null,
    'declaration-empty-line-before': null,
    'custom-property-empty-line-before': null,
    'comment-empty-line-before': null,
    'rule-empty-line-before': null,
    'color-function-notation': null,
    'alpha-value-notation': null,
    'media-feature-range-notation': 'prefix',
    'import-notation': null,
    'value-keyword-case': null,
    'property-no-vendor-prefix': null,
    'declaration-block-no-redundant-longhand-properties': null,
    'shorthand-property-no-redundant-values': null,
    'no-descending-specificity': null,
    'selector-pseudo-class-no-unknown': [true, { ignorePseudoClasses: ['global'] }],
  },
  overrides: [{
    // Здесь токены определяются, а не используются.
    files: ['**/tokens/**/*.css', '**/themes/**/*.css'],
    rules: { 'scale-unlimited/declaration-strict-value': null },
  }],
};
