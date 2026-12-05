import createClient, { type Client, type ClientOptions } from 'openapi-fetch';

/** Ошибка API в формате problem+json (RFC 9457), плюс сквозной идентификатор запроса. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly title: string,
    readonly detail: string | undefined,
    readonly requestId: string | undefined,
    /** Машинный код из `problem.code` (`limit_exceeded`, `rate_limited`, …): по нему экран выбирает текст, а не по статусу. */
    readonly code?: string,
    /** Доп. данные из `problem.extra` (`login_rejected` — `reason`, `limit_exceeded` — `limit`, `used`). */
    readonly extra?: unknown,
    /** Через сколько секунд повторять (`Retry-After` при `429`), если сервер сказал. */
    readonly retryAfterSecs?: number,
  ) {
    super(detail ?? title);
    this.name = 'ApiError';
  }
}

interface Problem { title?: string; detail?: string; code?: string; extra?: unknown }

/** Превращает ответ с ошибкой в `ApiError`; успешные ответы не трогает. Одно место для обоих клиентов. */
export async function throwOnError(response: Response): Promise<Response> {
  if (response.ok) return response;
  let problem: Problem = {};
  try {
    problem = (await response.clone().json()) as Problem;
  } catch {
    // тело не JSON: остаётся статус
  }
  const retryAfter = Number(response.headers.get('retry-after'));
  throw new ApiError(response.status, problem.title ?? response.statusText, problem.detail, response.headers.get('x-request-id') ?? undefined, problem.code, problem.extra, Number.isFinite(retryAfter) && retryAfter > 0 ? retryAfter : undefined);
}

/** Адрес API на текущем origin: `fetch` и `Request` принимают относительный путь, но не везде (jsdom, Node) — там нужен полный. */
const apiBase = () => (typeof location === 'undefined' ? '/api' : `${location.origin}/api`);

/** Создаёт типизированный клиент: путь `/api`, cookie того же origin, защитный заголовок от CSRF. */
export function createApiClient<Paths extends object>(options: ClientOptions = {}): Client<Paths> {
  const client = createClient<Paths>({
    baseUrl: apiBase(),
    credentials: 'same-origin',
    // `fetch` берём в момент вызова, а не при создании клиента: так общий клиент приложения видит подмену в тестах и полифилы.
    fetch: (request: Request) => globalThis.fetch(request),
    ...options,
    headers: { 'X-Requested-With': 'anime-hub', ...options.headers },
  });
  client.use({ onResponse: ({ response }) => throwOnError(response) });
  return client;
}
