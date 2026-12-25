/**
 * Замена `react-style-singleton`: пакет вставляет на страницу `<style>` с блокировкой прокрутки под диалогом (Radix), а политика безопасности такие
 * стили запрещает. Само правило лежит в `packages/ui/src/base.css` (`body[data-scroll-locked]`), здесь — пустышка с теми же именами.
 */
export const styleSingleton = () => () => null;
export const styleHookSingleton = () => () => {};
export const stylesheetSingleton = () => ({ add: () => {}, remove: () => {} });
