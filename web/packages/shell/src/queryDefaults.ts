/** Ошибку API распознаём по полям (`status`, `retryAfterSecs`), не по классу: оболочка не зависит от пакета API. Повторять стоит сетевой сбой, `5xx` и `429` (с паузой из `Retry-After`); остальные ошибки (`4xx`) повтор не лечит. */
const statusOf = (error: unknown): number => (typeof error === 'object' && error !== null && 'status' in error ? Number(error.status) : Number.NaN);
const retryAfterOf = (error: unknown): number => (typeof error === 'object' && error !== null && 'retryAfterSecs' in error ? Number(error.retryAfterSecs) : 0);
export const retryable = (error: unknown) => Number.isNaN(statusOf(error)) || statusOf(error) === 429 || statusOf(error) >= 500;

/**
 * Общие настройки запросов: данные свежи полминуты (возврат в окно и повторное открытие экрана не гонят запросы заново),
 * сбой повторяется до трёх раз с нарастающей паузой, а при `429` — через столько, сколько сказал сервер.
 */
export const QUERY_DEFAULTS = {
  staleTime: 30_000,
  retry: (count: number, error: unknown) => count < 3 && retryable(error),
  retryDelay: (count: number, error: unknown) => (retryAfterOf(error) > 0 ? Math.min(retryAfterOf(error), 10) * 1000 : Math.min(1000 * 2 ** count, 8000)),
};

