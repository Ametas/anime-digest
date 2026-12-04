import createClient, { type Client, type ClientOptions } from 'openapi-fetch';

/** Ошибка API в формате problem+json (RFC 9457), плюс сквозной идентификатор запроса. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly title: string,
    readonly detail: string | undefined,
    readonly requestId: string | undefined,
  ) {
    super(detail ?? title);
    this.name = 'ApiError';
  }
}

interface Problem { title?: string; detail?: string }

/** Превращает ответ с ошибкой в `ApiError`; успешные ответы не трогает. Одно место для обоих клиентов. */
export async function throwOnError(response: Response): Promise<Response> {
  if (response.ok) return response;
  let problem: Problem = {};
  try {
    problem = (await response.clone().json()) as Problem;
  } catch {
    // тело не JSON: остаётся статус
  }
  throw new ApiError(response.status, problem.title ?? response.statusText, problem.detail, response.headers.get('x-request-id') ?? undefined);
}

/** Создаёт типизированный клиент: путь `/api`, cookie того же origin, защитный заголовок от CSRF. */
export function createApiClient<Paths extends object>(options: ClientOptions = {}): Client<Paths> {
  const client = createClient<Paths>({
    baseUrl: '/api',
    credentials: 'same-origin',
    ...options,
    headers: { 'X-Requested-With': 'anime-hub', ...options.headers },
  });
  client.use({ onResponse: ({ response }) => throwOnError(response) });
  return client;
}
