// Админский API для приложения администратора.
// Файл создаёт `make gen` (web/packages/api/scripts/gen.mjs). Руками не правим.

export interface paths {
    "/v1/admin/catalog/franchises/blocks/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Снять запрет автоматической привязки тайтла к франшизам. Идемпотентно. */
        delete: operations["franchise_allow"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/franchises/detach": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Вынуть тайтл из франшизы и запретить ему автоматически к ней возвращаться (ошибочно слитые франшизы). Идемпотентно; пустая франшиза удаляется. */
        post: operations["franchise_detach"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/franchises/{id}/dissolve": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Распустить франшизу (с ключами) и пересобрать её тайтлы по слагам Shikimori: так расходятся франшизы, склеенные общим тайтлом (его сначала отсоединяют). */
        post: operations["franchise_dissolve"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/pins": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Закрепить внешний тайтл за каноническим вручную. Ручное решение сильнее автоматики и сохраняется. */
        post: operations["catalog_pin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/providers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Здоровье источников каталога: включён ли, возможности, выключатель, пауза после 429, счётчики, последняя ошибка. */
        get: operations["catalog_providers"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/providers/{code}/purge": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Удалить из каталога всё, что получено от провайдера (требование правообладателя, отзыв ключа). Необратимо. */
        post: operations["catalog_purge"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/quarantine": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Карантин каталога: записи, которые нельзя было принять или сопоставить автоматически. */
        get: operations["catalog_quarantine"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/quarantine/{id}/ignore": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Закрыть запись карантина без привязки. */
        post: operations["catalog_quarantine_ignore"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/unlink": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Разорвать соответствие: внешний тайтл отвязывается от канонического и больше не привязывается к нему автоматически. */
        post: operations["catalog_unlink"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Текущий администратор: имя в аудите и Telegram id. Страница админки показывает его в шапке. */
        get: operations["me"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/site/appearance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Текущий выбор администратора (то же, что видит сайт). */
        get: operations["admin_get"];
        /** Задать внешний вид сайта для всех (все три значения целиком; повтор безопасен). Изменение пишется в аудит. */
        put: operations["admin_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/subscriptions/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Отозвать подписку. Для подписок с автопродлением Telegram нужно ещё отменить в самом Telegram (см. поле в ответе). */
        delete: operations["revoke"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/users/{telegram_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Пользователь по Telegram id: профиль, тариф, подписки, последние платежи. */
        get: operations["view_user"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/users/{telegram_id}/subscriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Выдать подписку (источник `grant`). Период начинается с конца уже активной подписки того же тарифа. */
        post: operations["grant"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/admin/callback": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Возврат из виджета Telegram: проверяет метку, подпись, свежесть и членство в чате модерации, заводит админскую сессию.
         *     Ошибка — `303` на страницу входа с кодом в `?error=`; подробностей наружу нет.
         */
        get: operations["admin_callback"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/admin/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Выход администратора: отзывает сессию и стирает cookie. Без сессии тоже 204. */
        post: operations["admin_logout"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/admin/verify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Проверка для `forward_auth` Caddy: `204` только для действующей админской сессии, `404` во всех остальных случаях. Не 401 и не редирект:
         *     посторонний не должен узнать, что здесь админка. Каждая проверка продлевает простой сессии.
         */
        get: operations["admin_verify"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/admin/widget": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Настройки виджета админки и метка начатого входа (cookie `__Host-admin-login`). */
        get: operations["admin_widget"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /** @description Кто вошёл в админку. */
        AdminMe: {
            /** @description Имя принципала: `admin:tg<id>` для сессии админки, `admin:<имя>` для служебного токена. */
            name: string;
            /**
             * Format: int64
             * @description Telegram id администратора; у служебного токена нет.
             */
            telegram_id?: number | null;
        };
        AdminUserView: {
            /** Format: date-time */
            created_at: string;
            language: string;
            /** @description Последние 20 платежей. */
            payments: components["schemas"]["PaymentBrief"][];
            plan: components["schemas"]["PlanState"];
            status: string;
            subscriptions: components["schemas"]["SubscriptionInfo"][];
            /** Format: int64 */
            telegram_id: number;
            timezone: string;
            /** Format: int64 */
            user_id: number;
            username?: string | null;
        };
        Appearance: {
            /** @description Сезонные эффекты (снег, сакура, светлячки, листопад) разрешены. Выключенные администратором не включить и пользователю. */
            fx: boolean;
            /** @description `auto` (по календарю), `off` (без праздничного оформления) или праздник из списка: `newyear`, `defender`, `women`, `victory`, `halloween`. */
            holiday: string;
            /** @description `auto` (по дате) или принудительный сезон для всех: `winter`, `spring`, `summer`, `autumn`. Личный выбор пользователя сильнее. */
            season: string;
            /** Format: date-time */
            updated_at: string;
        };
        /** @enum {string} */
        BreakerState: "closed" | "open" | "half_open";
        /** @description Что умеет провайдер. Система использует только заявленное. */
        Capabilities: {
            adult_flag: boolean;
            batch_get: boolean;
            /** @description Постраничный обход каталога (разрешён условиями использования не у всех источников). */
            bulk_crawl: boolean;
            cross_ids: boolean;
            /**
             * @description Результаты поиска уже несут ключ франшизы (`SourceTitle::franchise`), и по нему страницу можно сгруппировать. Если `false`, а `franchises`
             *     включено, о принадлежности к франшизе известно только по запросу состава: каждый результат может открыть свою франшизу.
             */
            franchise_in_search: boolean;
            /** @description Умеет отдавать состав франшизы тайтла (все сезоны, фильмы, спешлы). */
            franchises: boolean;
            images: boolean;
            list_ongoing: boolean;
            russian_titles: boolean;
            schedule_jp: boolean;
            schedule_ru_dub: boolean;
            search: boolean;
            /**
             * @description Поиск по названию понимает только японское написание (и кану): английское, ромадзи и русское дают пустой ответ (Annict, проверено живыми запросами).
             *     Для такого источника слой каталога сначала находит японское название через другой источник (перекрёстный поиск).
             */
            search_japanese_only: boolean;
            user_lists: boolean;
        };
        DetachBody: {
            /** Format: int64 */
            title_id: number;
        };
        /** @description Результат отсоединения тайтла. */
        DetachResult: {
            /** @description Тайтл заблокирован для автоматической привязки (всегда `true` после вызова). */
            blocked: boolean;
            /**
             * Format: int64
             * @description Франшиза, из которой тайтл вынут; `null`, если он ни в какой не состоял.
             */
            franchise_id?: number | null;
            /** Format: int64 */
            title_id: number;
        };
        /** @description Результат роспуска франшизы. */
        DissolveResult: {
            /** Format: int64 */
            franchise_id: number;
            /**
             * Format: int64
             * @description Сколько франшиз собрано заново из слагов Shikimori (без заблокированных тайтлов).
             */
            rebuilt: number;
            /**
             * Format: int64
             * @description Сколько тайтлов было во франшизе.
             */
            titles: number;
        };
        GrantRequest: {
            /**
             * Format: int64
             * @description На сколько дней (1..3650); пусто = бессрочно.
             */
            days?: number | null;
            plan_code: string;
            /** @description Причина: попадает в аудит. */
            reason: string;
        };
        PaymentBrief: {
            /** Format: int64 */
            amount: number;
            /** @description Платёж сохранён без выдачи доступа (см. `anomaly` в записи платежа). */
            anomaly?: string | null;
            /** Format: date-time */
            created_at: string;
            currency: string;
            /** Format: int64 */
            id: number;
            /** Format: date-time */
            refunded_at?: string | null;
            status: string;
            /** Format: int64 */
            subscription_id?: number | null;
        };
        PinBody: {
            /** @description Идентификатор тайтла у провайдера. */
            external_id: string;
            /** @description Причина: попадает в журнал сопоставлений. */
            note?: string | null;
            provider: string;
            /**
             * Format: int64
             * @description Канонический тайтл, к которому привязываем.
             */
            title_id: number;
        };
        PlanState: {
            auto_renew?: boolean | null;
            code: string;
            /**
             * Format: date-time
             * @description Конец подписки; пусто у бессрочной и у `free`.
             */
            ends_at?: string | null;
            name: string;
            /** @description `payment`, `grant`, `promo`, `referral`; пусто у `free`. */
            source?: string | null;
            /** Format: int64 */
            subscription_id?: number | null;
        };
        /**
         * @description Статус допуска источника из политики (`docs/sources-policy.md`). Доступ дают только `Confirmed` и `OwnerAccepted`.
         * @enum {string}
         */
        PolicyStatus: "confirmed" | "owner_accepted" | "needs_permission" | "forbidden" | "unknown";
        /** @description Тело ошибки. */
        Problem: {
            /**
             * @description Машинный код: `unauthorized`, `forbidden`, `invalid_payload`, `not_found`, `feature_disabled`,
             *     `limit_exceeded`, `rate_limited`, `source_unavailable`, `conflict`, `already_subscribed`, `payment_invalid`, `internal`.
             */
            code: string;
            detail: string;
            /** @description Доп. данные по коду: для `limit_exceeded` — `limit`, `used`; для `feature_disabled` — `feature`. */
            extra?: unknown;
            request_id?: string | null;
            /** Format: int32 */
            status: number;
            title: string;
            /** @description Ссылка-идентификатор типа ошибки. */
            type: string;
        };
        /** @description Видимое состояние источника: для эндпоинта админки и строк лога. */
        ProviderHealth: {
            breaker: components["schemas"]["BreakerState"];
            /**
             * Format: int64
             * @description Через сколько секунд выключатель перейдёт в пробный режим.
             */
            breaker_open_secs?: number | null;
            /** Format: int64 */
            error_count: number;
            /** @description Последняя ошибка (коротко, без адресов и секретов). */
            last_error?: string | null;
            /** Format: date-time */
            last_error_at?: string | null;
            /** Format: date-time */
            last_ok_at?: string | null;
            /** Format: int64 */
            ok_count: number;
            /** Format: int64 */
            opened_count: number;
            provider: string;
            /**
             * Format: int64
             * @description Сколько секунд источник ещё «молчит» после ответа 429.
             */
            quarantine_secs?: number | null;
        };
        /** @description Строка эндпоинта здоровья: действующая конфигурация и состояние источника. */
        ProviderStatus: {
            /** @description Источник перечислен в `CATALOG_PROVIDERS`, но политика его не допускает: он не синхронизируется и недоступен. */
            blocked_by_policy: boolean;
            capabilities?: components["schemas"]["Capabilities"] | null;
            enabled: boolean;
            health?: components["schemas"]["ProviderHealth"] | null;
            /** @description Статус допуска из политики источников. */
            policy: components["schemas"]["PolicyStatus"];
            provider: string;
        };
        ProvidersHealth: {
            /** @description Все известные провайдеры: включённые — с возможностями и состоянием (выключатель, 429, счётчики), выключенные — только признак. */
            providers: components["schemas"]["ProviderStatus"][];
        };
        PurgeBody: {
            /** @description Должен совпасть с кодом провайдера в пути: защита от случайного вызова. */
            confirm: string;
        };
        PurgeResult: {
            /** @description Сколько тайтлов пересобрано без данных провайдера. */
            rebuilt_titles: number;
        };
        PutAppearance: {
            fx: boolean;
            holiday: string;
            season: string;
        };
        QuarantineItem: {
            /** @description Кандидаты на сопоставление (id тайтлов и причина), если они были. */
            candidates: unknown;
            /** Format: date-time */
            created_at: string;
            detail?: string | null;
            external_id: string;
            /** Format: int64 */
            id: number;
            /** @description `unknown_entity`, `ambiguous_match`, `id_conflict`, `parse_error`. */
            kind: string;
            provider: string;
            /** Format: date-time */
            resolved_at?: string | null;
            /** @description `open`, `resolved`, `ignored`. */
            status: string;
        };
        QuarantineList: {
            items: components["schemas"]["QuarantineItem"][];
            /**
             * Format: int64
             * @description Сколько открытых записей всего (по фильтру провайдера).
             */
            open_total: number;
        };
        RevokeResult: {
            subscription: components["schemas"]["SubscriptionInfo"];
            /**
             * @description У подписки с автопродлением Telegram продолжит списывать Stars: её нужно отменить в Telegram
             *     (`editUserStarSubscription`) или вернуть платёж, иначе следующее продление выдаст доступ заново.
             */
            telegram_cancel_required: boolean;
        };
        SubscriptionInfo: {
            auto_renew: boolean;
            /** Format: date-time */
            ends_at?: string | null;
            /** Format: int64 */
            id: number;
            plan_code: string;
            /** @description `payment`, `grant`, `promo`, `referral`. */
            source: string;
            /** Format: date-time */
            starts_at: string;
            /** @description `active`, `expired`, `canceled`, `refunded`. */
            status: string;
        };
        UnlinkBody: {
            external_id: string;
            provider: string;
        };
        UnlinkResult: {
            /**
             * Format: int64
             * @description Тайтл, от которого отвязали; пусто — такого соответствия не было.
             */
            title_id?: number | null;
        };
        /** @description Всё, что нужно странице входа, чтобы показать виджет. */
        WidgetConfig: {
            /** @description Имя бота (без `@`) для `data-telegram-login`; API берёт его у Telegram (`getMe`). */
            bot_username: string;
            /** @description Метка начатого входа: добавляется в `data-auth-url` как `?state=`. Такая же лежит в cookie `__Host-login`. */
            state: string;
        };
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    franchise_allow: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Запрет снят */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    franchise_detach: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DetachBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DetachResult"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    franchise_dissolve: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор франшизы каталога */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DissolveResult"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_pin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PinBody"];
            };
        };
        responses: {
            /** @description Закреплено, тайтлы пересобраны */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_providers: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ProvidersHealth"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_purge: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description код провайдера: shikimori, anilist, mal, anilibria */
                code: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PurgeBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PurgeResult"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_quarantine: {
        parameters: {
            query?: {
                /** @description `open` (по умолчанию), `resolved`, `ignored`. */
                status?: string;
                provider?: string;
                /** @description 1..=200, по умолчанию 50. */
                limit?: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QuarantineList"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_quarantine_ignore: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id записи карантина */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Закрыта */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    catalog_unlink: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UnlinkBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnlinkResult"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminMe"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Appearance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutAppearance"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Appearance"];
                };
            };
            /** @description Неизвестный праздник или сезон */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    revoke: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id подписки */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RevokeResult"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    view_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя */
                telegram_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminUserView"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    grant: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя */
                telegram_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["GrantRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SubscriptionInfo"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_callback: {
        parameters: {
            query: {
                /** @description Метка из /v1/auth/admin/widget; должна совпасть с cookie `__Host-admin-login` */
                state: string;
                /** @description Поля виджета Telegram (id, first_name, username, photo_url, auth_date, hash) передаются как есть */
                id: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Успех: cookie `__Host-admin` и страница с переходом на главную. Ошибка: `303` на `/login/?error=<код>`; коды: state, signature, expired, replay, malformed, rate, disabled, internal */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    admin_logout: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Сессия отозвана, cookie стёрта */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нет заголовка `X-Requested-With: anime-hub` или чужой Origin */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_verify: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Действующая админская сессия */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нет сессии, она истекла или это не администратор */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_widget: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WidgetConfig"];
                };
            };
            /** @description Вход в админку не настроен (нет токена бота модерации или чата модерации) */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Telegram не ответил на getMe */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
}
