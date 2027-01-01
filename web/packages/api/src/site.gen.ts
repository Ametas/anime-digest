// Публичный API для сайта (админских путей здесь нет).
// Файл создаёт `make gen` (web/packages/api/scripts/gen.mjs). Руками не правим.

export interface paths {
    "/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Живость: процесс отвечает. Зависимости не проверяются (для этого `/ready`). */
        get: operations["health"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/ready": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Готовность: база и Redis отвечают. */
        get: operations["ready"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/achievements/art/{icon_id}/{rarity}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Картинка награды с загруженной иконкой (SVG: фон, иконка и рамка редкости). Ссылку отдают коллекция и полка профиля; она не меняется,
         *     пока не меняется иконка, поэтому кешируется надолго. Иконка выключенного правила не отдаётся.
         */
        get: operations["art"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/access/passkey/options": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Параметры входа по passkey для администратора, вошедшего на сайт. Нет ключей — `409` (сессию открывает `/v1/auth/access/session`). */
        post: operations["admin_passkey_login_options"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/access/passkey/verify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ответ браузера на вход: проверяет подпись ключом администратора и открывает админскую сессию (cookie `__Host-admin`). */
        post: operations["admin_passkey_login_verify"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/access/session": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Повышение сессии подтверждением сайтовой сессии администратора. Альтернатива входу по passkey: наличие ключей этот способ не закрывает. */
        post: operations["admin_session"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/access/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что нужно сайту, чтобы показать вход в админку. Не администратору (и не вошедшему) — 404. */
        get: operations["admin_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Выход: отзывает текущую сессию и стирает cookie. Без сессии тоже 204. */
        post: operations["logout"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/logout-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Выйти на всех устройствах: отзывает все сессии пользователя. */
        post: operations["logout_all"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/merge": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что сольётся: имена, способы входа и размеры дневников обоих аккаунтов. */
        get: operations["merge_preview"];
        put?: never;
        /**
         * Слить аккаунты. Отменить нельзя. Второй аккаунт исчезает вместе со своими сессиями; если исчез тот, в который вошли, браузер получает
         *     сессию оставшегося.
         */
        post: operations["merge_accounts"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/oauth/finish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Завершить вход или привязку. Отказ — `401 login_rejected` с причиной в `extra.reason`: `state` (метка чужая, устарела или уже использована),
         *     `expired` (сервис не принял код), `provider` (сервис не ответил), `disabled` (аккаунт заблокирован), `session` (вошёл уже другой человек),
         *     `merge` (этим способом человек входит в другой свой аккаунт: их можно слить, `/v1/auth/merge`), `taken` (слить нельзя: Telegram есть у обоих), `another` (у человека привязан другой аккаунт сервиса).
         */
        post: operations["oauth_finish"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/oauth/{provider}/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Начать вход или привязку: адрес страницы подтверждения и метка в cookie `__Host-oauth`. */
        post: operations["oauth_start"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/providers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Какие кнопки входа показать рядом с Telegram. */
        get: operations["login_providers"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/telegram/config": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Данные для кнопки «Войти через Telegram» и метка начатого входа (ставится в cookie `__Host-login`). */
        get: operations["login_config"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/telegram/link": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Привязать Telegram к аккаунту, в который вошли через другой сервис: после этого дневник в боте и на сайте один.
         *     Поля и причины отказа — как у `/v1/auth/telegram/login`, плюс `session`, `merge`, `taken` и `another`.
         */
        post: operations["telegram_link"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/telegram/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Вход: проверяет метку, подпись и свежесть полей Telegram, заводит сессию и ставит cookie `__Host-session`.
         *     Отказ — `401 login_rejected` с причиной в `extra.reason`: `state`, `signature`, `expired`, `replay`, `malformed`, `disabled`.
         */
        post: operations["login"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/auth/telegram/miniapp": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Вход из миниаппа: Telegram сам подписывает, кто его открыл. Вызывается при каждом запуске, даже если сессия есть: аккаунтов Telegram на
         *     устройстве бывает несколько, а cookie у них общие. Сессия того же человека остаётся как была (ответ без cookie), чужая заменяется.
         *     Отказ — `401 login_rejected` с причиной в `extra.reason`: `signature`, `expired`, `replay`, `malformed`, `disabled`.
         */
        post: operations["miniapp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/bots": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Боты экосистемы, которых показываем людям: название, описание, ссылка. Служебных ботов здесь нет. */
        get: operations["list_bots"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/bots/self": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Бот сообщает свой Telegram username (результат getMe), чтобы остальные могли строить ссылки на него.
         *     Меняется только собственная строка бота (код берётся из токена).
         */
        put: operations["register_self"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Поиск только по каталогу; экранам сайта и ботов нужен `source-search`: он ищет в каталоге и источниках в одном формате.
         *     Поиск тайтлов по названию (основное, оригинальное, синонимы). 18+ и скрытые тайтлы не возвращаются никогда.
         *     Если локальных результатов мало, один раз (на запрос за 10 минут) подтягивается Shikimori с жёстким потолком по времени;
         *     недоступность Shikimori на ответ не влияет.
         */
        get: operations["search_catalog"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/selection": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Каталог вошедшего: подборка по жанрам и периоду выхода со статусами дневника. Порядок и условия — как у `/v1/public/selection`. */
        get: operations["get_catalog_selection"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/source-franchise": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Состав франшизы тайтла источника: сезоны, фильмы и спешлы в порядке выхода, в формате результатов поиска. Как и поиск, ничего не пишет в БД.
         *     Ответ `200` приходит и при сбое источника: итог в `status`. `404` — источник не допущен или не отдаёт франшизы; `400` — плохой запрос. 18+ не возвращается никогда.
         */
        get: operations["get_source_franchise"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/source-search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Поиск для сайта и ботов: по каталогу и живой, в источнике. Живой запрос уходит в источник сразу и **не пополняет каталог**; кеш — только Redis с коротким сроком.
         *     Ответ `200` приходит и при сбое источника: итог в `status` (`ok`, `empty`, `unavailable`, `rate_limited`) с признаком повтора.
         *     `404` — источник не допущен, выключен или неизвестен; `400` — плохой запрос или `source=all`. 18+ не возвращается никогда.
         */
        get: operations["search_source"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/source-titles/{source}/{external_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Карточка результата живого поиска: данные берутся из кеша поиска или запросом к источнику по идентификатору; в БД ничего не пишется.
         *     `404` — источник не допущен, тайтла нет у источника, он скрыт или 18+; `429` — квота запросов к источникам; `503` — источник недоступен.
         */
        get: operations["get_source_title"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/sources": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Источники, доступные пользователю для живого поиска: только допущенные политикой (`confirmed`, `owner_accepted`) и включённые.
         *     Список пуст, если живого поиска нет; тогда остаётся поиск по каталогу (`/v1/catalog/search`).
         */
        get: operations["list_search_sources"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/titles/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Карточка тайтла и запись дневника пользователя по нему (одним запросом). */
        get: operations["get_title"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/catalog/titles/{id}/similar": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** «С этим смотрят»: похожие тайтлы по спискам Shikimori, только видимые в каталоге, в порядке списка (до 12). Пусто, пока список не загружен. */
        get: operations["get_title_similar"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/channel/digest": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["digest_exchange"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/channel/editorial": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["editorial_exchange"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/channel/editorial/topic": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["editorial_topic"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/channel/editorial/votes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["editorial_votes"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/channel/posts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Бот сообщает, что нового и чего больше нет в канале, и берёт следующую порцию проверок и удалений. */
        post: operations["channel_sync"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/events/test": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Кладёт тестовое событие в адресный Redis Stream `events` (проверка цепочки API → бот). */
        post: operations["test_event"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Профиль и общие настройки. Пользователь создаётся при первом обращении. */
        get: operations["get_me"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /** Изменить часовой пояс (IANA), язык и имя. Передавать нужно только меняемые поля. */
        patch: operations["patch_me"];
        trace?: never;
    };
    "/v1/me/achievements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Прогресс по текущему дневнику. За календарный год учитываются только события активности без импорта. */
        get: operations["my_achievements"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/bot-state": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Бот сообщает факт про пользователя: старт, активность, блокировка, разблокировка. Нужно для рассылок («кому можно писать»). */
        post: operations["bot_state"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/activity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Активность по дням (тепловая карта) и серия дней подряд: в какие дни отмечены серии. Дни — по часовому поясу пользователя, по журналу дневника;
         *     импорт списка действием не считается. Все дни окна присутствуют, в том числе пустые.
         */
        get: operations["diary_activity"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/commands": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Доступны ли команды дневника и с какими границами. Распознавание речи здесь не проверяется. */
        get: operations["diary_commands"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/commands/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Фраза или правка → черновик «было → станет». Ничего не записывает: сохраняют обычные ручки записей. */
        post: operations["preview_diary_command"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/dub-subscriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мои подписки на выход русской озвучки и остаток лимита. `404`, если функция выключена (флаг или недопущенный источник озвучки). */
        get: operations["list_dub_subscriptions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/dub-subscriptions/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Подписаться на выход русской озвучки тайтла (идемпотентно). Лимит числа подписок задаёт тариф. Нельзя подписаться на тайтл без озвучки (`409`). */
        put: operations["subscribe_dub"];
        post?: never;
        /** Отписаться от выхода русской озвучки тайтла (идемпотентно). */
        delete: operations["unsubscribe_dub"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/entries": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Список записей с курсорной пагинацией. 18+ и скрытые тайтлы не показываются. */
        get: operations["list_diary_entries"];
        put?: never;
        /**
         * Добавить тайтл в дневник. Если запись уже есть, возвращается она (`created = false`). Лимит записей тарифа проверяется
         *     здесь: при превышении `429 limit_exceeded` (бот предлагает Pro). 18+ и скрытые тайтлы добавить нельзя (`404`).
         */
        post: operations["create_diary_entry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/entries/from-source": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Добавить в дневник результат живого поиска: тайтл сопоставляется с каталогом по идентификаторам (дубля не создаётся, даже если он уже
         *     добавлен из другого источника), иначе создаётся из данных источника. Тайтл 18+ не добавляется ни при каком сочетании источников.
         *     Лимит тарифа проверяется до приёма тайтла. Происхождение пишется в журнал и в событие `diary.entry_added` (поле `provider`).
         */
        post: operations["create_diary_entry_from_source"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/entries/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Запись по тайтлу. */
        get: operations["get_diary_entry"];
        put?: never;
        post?: never;
        /** Убрать тайтл из дневника (место на тарифе освобождается). */
        delete: operations["delete_diary_entry"];
        options?: never;
        head?: never;
        /**
         * Изменить запись абсолютными значениями (`progress` — целевая серия, а не «+1»). Повтор той же операции безопасен.
         *     В ответе `completed_now = true`, если запись только что завершена.
         */
        patch: operations["patch_diary_entry"];
        trace?: never;
    };
    "/v1/me/diary/entries/{title_id}/known-read": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Отметить прочитанными главы манги, знакомые по аниме (`known_chapters`): они войдут в статистику. Повтор безопасен. */
        post: operations["mark_known_read"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/entries/{title_id}/link": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Ссылка «где смотрел» у записи дневника. `404` — записи нет или ссылка не задана. Статус сайта: `pending` (ещё не проверен) или `approved`.
         *     Ссылки на отклонённые модерацией сайты не хранятся: при отклонении сайта они молча удаляются.
         */
        get: operations["get_watch_link"];
        /**
         * Сохранить (заменить) ссылку записи. Сохраняется сразу; сайт, которого ещё не видели, уходит на проверку админам. `400` — адрес не годится
         *     (не http/https, IP, `localhost`, логин в адресе, слишком длинный), `404` — тайтла нет в дневнике, `409` (`detail` = `site_rejected`) — сайт
         *     отклонён модерацией, ссылку на него добавить нельзя (прежняя ссылка записи остаётся).
         */
        put: operations["put_watch_link"];
        post?: never;
        /** Убрать ссылку записи (идемпотентно). */
        delete: operations["delete_watch_link"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/entries/{title_id}/neighbors": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Соседи записи по франшизе для кнопок «Пред» / «След»: только записи пользователя, в порядке выхода. Тайтл без франшизы — `total = 0`. */
        get: operations["get_entry_neighbors"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/facets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Жанровые фасеты дневника для фильтров списка: самые частые жанры среди записей пользователя и сколько в каждом тайтлов (с учётом статуса). */
        get: operations["get_diary_facets"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/franchises": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Франшизы пользователя для фильтра над списком: те же, что группируются в `/v1/me/diary/groups` (две и больше записи), по названию.
         *     С `status` у каждой есть `matching_count` — сколько записей этого статуса (0 — вкладка франшизы пуста). Название по предпочитаемому источнику.
         */
        get: operations["list_diary_franchises"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/franchises/from-source": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Добавить в дневник состав франшизы, найденной в поиске по источнику (франшизы может не быть в каталоге): `source` и `external_id` — любой тайтл франшизы
         *     у источника с франшизами. Участники добавляются как результаты поиска (без дублей, 18+ не добавляется), лимит тарифа проверяется на каждом
         *     (`limit_reached`). Учитывается «только основная история» (поле запроса или настройка пользователя). Повтор безопасен.
         */
        post: operations["add_diary_franchise_from_source"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/franchises/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Франшиза пользователя: все его записи в ней в порядке выхода. `404`, если франшизы нет или у пользователя в ней нет записей. */
        get: operations["get_diary_franchise"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/franchises/{id}/add-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Добавить в дневник весь состав франшизы: тайтлы, которых там ещё нет, добавляются так же, как результаты поиска (без дублей, 18+ не добавляется).
         *     Состав берётся у допущенного источника, который знает франшизу. Лимит тарифа проверяется на каждом тайтле: при исчерпании остановка (`limit_reached = true`),
         *     добавленное остаётся. Повтор безопасен. `404` — франшизы нет или её не знает ни один источник с франшизами; `409` — таких источников нет.
         */
        post: operations["add_diary_franchise"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/franchises/{id}/source": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Применить источник ко всей франшизе: каждому видимому тайтлу, у которого есть записи этого источника. Вызывается после явного согласия человека
         *     на предложение из `put_title_source`. `source = null` — сбросить выбор у всех тайтлов франшизы. `404` — франшизы нет, источник не допущен.
         */
        put: operations["put_franchise_source"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/groups": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Список записей, сгруппированный по франшизам: франшиза с двумя и более записями пользователя — одна строка (`franchise`), остальные записи —
         *     обычные строки (`entry`). Группа попадает во вкладку статуса, если в ней есть запись этого статуса. Курсорная пагинация, 18+ и скрытые тайтлы не показываются.
         */
        get: operations["list_diary_groups"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/imports": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Запустить импорт публичного списка из внешнего источника (`source`: включённый провайдер со списками пользователей). Ответ приходит сразу, работу делает воркер; прогресс — `GET /v1/me/diary/imports/{id}`.
         *     Доступно по флагу тарифа `diary.import` (иначе `403 feature_disabled`); не больше одной активной задачи (`409`).
         */
        post: operations["start_diary_import"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/imports/active": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Активная задача импорта пользователя (если есть): бот восстанавливает по ней экран прогресса. */
        get: operations["active_diary_import"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/imports/file": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Запустить импорт из файла, который пользователь выгрузил сам (MyAnimeList XML, обычный или gzip; подходят и экспорты Shikimori, Kitsu и конвертеры
         *     из других сервисов), список аниме или манги — раздел назван в самом файле. Тело запроса — сам файл, не больше 20 МБ. Файл разбирается сразу: нечитаемый даёт задачу `failed` с кодом ошибки
         *     (`file_not_mal_xml`, `file_not_anime`, `file_too_big`, `empty_list`), годный — `queued`, дальше работает воркер. Флаг тарифа `diary.import`
         *     (иначе `403 feature_disabled`); не больше одной активной задачи (`409`).
         */
        post: operations["start_diary_import_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/imports/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Задача импорта и её счётчики. */
        get: operations["get_diary_import"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/links": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Все ссылки «где смотрел» пользователя одним ответом: по ним карточки списка показывают кнопку «Смотреть» без запроса на каждую запись.
         *     Ссылки видны только владельцу.
         */
        get: operations["list_watch_links"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/list-view": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Вид списка дневника, который помнит API: вкладка (статус), сортировка и жанр. Бот и сайт открывают список в том виде, в каком его оставил пользователь. */
        get: operations["get_diary_list_view"];
        /** Запомнить вид списка дневника (все три значения целиком: `null` в `status` — все статусы, в `genre_id` — все жанры). */
        put: operations["put_diary_list_view"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/manga-invites/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ответить на приглашение маскота почитать мангу (`TitleCard.invite`). `continue` и `start` добавляют её в «Читаю», `later` убирает приглашение. */
        post: operations["answer_manga_invite"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Настройки модуля (флаги только хранятся). */
        get: operations["get_diary_settings"];
        /** Заменить настройки модуля (оба флага; повтор безопасен). */
        put: operations["put_diary_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/stats": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Статистика: тайтлы по статусам, серии, примерное время, средняя оценка, жанры, распределение оценок.
         *     Период `year` считается по журналу за последние 365 дней.
         */
        get: operations["diary_stats"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/summary": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Счётчики записей по статусам, всего и остаток лимита тарифа (для меню бота). */
        get: operations["diary_summary"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/diary/titles/{title_id}/source": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Выбрать источник данных для одного тайтла (карточка → «Изм.» у подписи источников). Выбор действует только для этого тайтла и перекрывает
         *     общий из настроек; `source = null` — сбросить. В ответе — предложение применить выбор ко всей франшизе (если есть что переключать). `404` — тайтла нет
         *     или он скрыт, источник не допущен.
         */
        put: operations["put_title_source"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/entitlements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мой тариф и все мои фичи с остатками лимитов. Кеша нет: данные всегда свежие. */
        get: operations["get_entitlements"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/features/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние одной фичи по ключу (например `diary.max_entries`). */
        get: operations["get_feature"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мои друзья (идентификатор друга — `link_id`; Telegram-данных нет) и остаток лимита. */
        get: operations["list_friends"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/blocks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мои блокировки. */
        get: operations["list_friend_blocks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/blocks/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Снять блокировку (идемпотентно). Дружба не восстанавливается: нужно новое приглашение. */
        delete: operations["unblock_friend"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/by-title/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Друзья, у которых тайтл есть в дневнике: статус, серия и (с уровня `ratings`) оценка. Друзья, закрывшие дневник, не показываются совсем.
         *     Один запрос на шторку тайтла вместо запроса на каждого друга. Ответ нельзя кешировать на клиенте: отзыв действует сразу.
         */
        get: operations["get_title_friends"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/feed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** «Что нового»: события всех друзей, открывших вам ленту (уровень `history`), аниме и манга вместе, новые первыми. */
        get: operations["get_friends_feed"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/invites": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мои приглашения (без кодов). */
        get: operations["list_friend_invites"];
        put?: never;
        /** Создать приглашение (код показывается один раз). Лимит приглашений в сутки — по тарифу (`429`). */
        post: operations["create_friend_invite"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/invites/accept": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Принять приглашение (осознанное действие). Идемпотентно для тех, кто уже друзья; лимит друзей — `429`. */
        post: operations["accept_friend_invite"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/invites/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Предпросмотр приглашения: кто приглашает. Любая причина, по которой код не подходит, — один и тот же `404`. Попытки ограничены (`429`). */
        post: operations["preview_friend_invite"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/invites/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Отозвать приглашение (идемпотентно). */
        delete: operations["revoke_friend_invite"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/names": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Записать имена друзей, полученные у Telegram. Принимаются только друзья вызывающего и только пустые имена: известное имя не перезаписывается. */
        post: operations["put_friend_names"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/now": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что друзья смотрят сейчас и когда были активны. Только открывшие вам дневник; время — у тех, кто открыл ленту. Не кешировать: отзыв действует сразу. */
        get: operations["get_friends_now"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Как меня видят друзья и общий выключатель приёма рекомендаций. */
        get: operations["get_friend_settings"];
        put: operations["put_friend_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/shares": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Присланные мне рекомендации, которые ждут ответа. */
        get: operations["list_incoming_shares"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/shares/{id}/accept": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Принять рекомендацию: тайтл добавляется в дневник («в планах») по обычным правилам (лимит тарифа, дубли, видимость). */
        post: operations["accept_friend_share"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/shares/{id}/decline": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Отклонить рекомендацию (идемпотентно); отправителя не уведомляют. */
        post: operations["decline_friend_share"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/unnamed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Друзья без имени (нет ни alias, ни имени из Telegram): их Telegram-идентификаторы, чтобы бот спросил имена у Telegram и прислал в `POST /me/friends/names`.
         *     Идентификаторы нужны только боту; на экраны они не попадают.
         */
        get: operations["list_unnamed_friends"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Один друг. Чужой, удалённый, заблокированный и несуществующий `link_id` неразличимы: `404`. */
        get: operations["get_friend"];
        put?: never;
        post?: never;
        /** Убрать из друзей: доступ пропадает сразу, ожидающие отправки и уведомления между вами гасятся. Повторный вызов — `404`. */
        delete: operations["remove_friend"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/block": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Заблокировать друга: связь и доступ исчезают сразу, заблокированного не уведомляют. Повторный вызов — `404`. */
        post: operations["block_friend"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/diary": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Дневник друга по выданному им уровню (`list` и выше). При уровне `none` ответ пустой без счётчиков; оценки — с уровня `ratings`; заметок нет никогда.
         *     Чужая, удалённая и заблокированная связь — единый `404`. Ответы нельзя кешировать на клиенте: отзыв действует сразу.
         */
        get: operations["get_friend_diary"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Лента событий друга (уровень `history`): добавил, сменил статус, отметил серию, оценил. Ниже уровня — пустой ответ с текущим `access`. */
        get: operations["get_friend_history"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/prefs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Что показывать этому другу (`none/list/ratings/history`) и принимать ли от него рекомендации. По умолчанию всё закрыто; отзыв действует сразу. */
        put: operations["put_friend_prefs"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/profile": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Профиль друга ровно в той мере, в какой он разрешил: итоги и «смотрит сейчас» с уровня `list`, оценки и любимое с `ratings`, лента с `history`. Чужая, удалённая
         *     и заблокированная связь — единый `404`. Никнейма и тарифа друга в ответе нет.
         */
        get: operations["get_friend_profile"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/friends/{link_id}/shares": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Отправить тайтл другу (рекомендация; текста нет). Повтор той же рекомендации идемпотентен. Суточный лимит и лимит ожидающих на друга — `429`.
         *     Отправитель не узнаёт, принял ли получатель, отклонил, проигнорировал или выключил приём.
         */
        post: operations["send_friend_share"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/identify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Доступна ли функция и сколько поисков осталось сегодня. Сайт показывает пункт меню, только когда ответ `200`. */
        get: operations["get_identify_status"];
        put?: never;
        /** Найти тайтл по кадру: тело запроса — сам файл (JPEG, PNG, WebP или GIF до 10 МБ). Кадр сторонней службе поиска отправляется и не сохраняется. */
        post: operations["identify_frame"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/logins": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мои способы входа на сайт. */
        get: operations["list_logins"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/logins/{provider}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Отвязать способ входа. Telegram и единственный оставшийся способ не отвязываются. В ответе — что осталось. */
        delete: operations["remove_login"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/notify/deliveries/{id}/ack": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Реакция на уведомление: `open` — открыл дневник, `unsubscribe` — отписался (подписка снимается). Идемпотентно. Чужое уведомление — `404`. */
        post: operations["ack_notify_delivery"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/notify/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Время уведомления пользователя (с учётом тарифа). */
        get: operations["get_notify_settings"];
        /**
         * Сменить время уведомления: текстом (`lead`: «3ч», «1ч34м», «час 25», «1 час 25 минут») или минутами (`lead_minutes`, 0..180; 0 — в момент выхода).
         *     Только Pro (`403 feature_disabled`); непонятный текст — `400` с подсказкой формата.
         */
        put: operations["put_notify_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/notify/subscriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Подписки пользователя на выход серий (активные и завершающиеся) и остаток лимита тарифа. */
        get: operations["list_notify_subscriptions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/notify/titles/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние уведомлений по тайтлу для подменю: можно ли подписаться, подписан ли, абзац об озвучке, подписка на выход озвучки, время уведомления. */
        get: operations["get_title_notify"];
        /** Подписаться на выход серий тайтла (идемпотентно; повтор может изменить `with_dub`). Лимит подписок задаёт тариф. Завершённый тайтл — `409`. */
        put: operations["subscribe_title_notify"];
        post?: never;
        /** Отписаться от выхода серий тайтла (идемпотентно). */
        delete: operations["unsubscribe_title_notify"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/profile": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Свой профиль: итоги дневника, «смотрю сейчас», любимое, жанры, лента событий. Показывается целиком. */
        get: operations["get_my_profile"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/profile/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что я показываю в профиле друзьям: выключатели блоков поверх уровня доступа. Своя страница профиля показывает всё. */
        get: operations["get_profile_settings"];
        /** Изменить выключатели профиля: отсутствующее поле не меняется. */
        put: operations["put_profile_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Подбор по каталогу без нейросети: тайтлы под ваш вкус (по вашим оценкам и жанрам) в рамках фильтров, с учётом дневника и франшиз.
         *     В ответе размер пула: сколько подходящего есть в этих рамках.
         */
        get: operations["get_recommendations"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/ai": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Доступен ли ИИ-подбор пользователю, какие характеры маскота есть и сколько ходов осталось сегодня. */
        get: operations["get_ai_chat"];
        put?: never;
        /**
         * Вопрос маскоту по дневнику пользователя. Принимается сразу, ответ забирают по номеру: `GET /v1/me/recommendations/ai/{id}`. Ход тратит дневной
         *     лимит; если модель не ответила, ход возвращается. Повтор с тем же номером отдаёт состояние начатого вопроса и ход не тратит, а неудавшийся
         *     задаёт заново. Вопрос не по теме получает отказ (`refused`) и тоже тратит ход.
         */
        post: operations["ask_ai_chat"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/ai/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Ответ маскота по номеру вопроса: ещё думает, готов или не ответил. Ответ хранится час. */
        get: operations["get_ai_answer"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/continuations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Продолжения: тайтлы, которые продолжают то, что вы смотрите или досмотрели (и которых нет в дневнике), с пометкой, продолжением чего они
         *     являются. Побочные истории и приквелы сюда не входят; предыдущая часть брошена или не понравилась — продолжения нет.
         */
        get: operations["get_continuations"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/dismissed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Скрытые из подбора тайтлы («Не интересно»), последние первыми. Здесь же их можно вернуть. */
        get: operations["list_recommendation_dismissed"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/dismissed/{title_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** «Не интересно»: скрыть тайтл и его франшизу из подбора (бессрочно, до отмены). Повтор не ошибка; в дневник и статистику это не пишется. */
        put: operations["dismiss_recommendation"];
        post?: never;
        /** Отменить «Не интересно»: вернуть тайтл и его франшизу в подбор. Повтор не ошибка. */
        delete: operations["restore_recommendation"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/facets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Значения для фильтров страницы рекомендаций: виды, диапазон лет, жанры, теги каталога и охват разметки. */
        get: operations["get_recommendation_facets"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/on-hold": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** «Вернуться к отложенному»: тайтлы дневника в статусе «отложено», сначала те, чья франшиза зашла лучше, потом по давности. Франшиза, которая явно не зашла, не предлагается. */
        get: operations["get_on_hold"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/taste": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что подбор знает о вашем вкусе: любимые и нелюбимые жанры и теги по вашему дневнику. Показывается на странице, чтобы подбор можно было проверить. */
        get: operations["get_recommendation_taste"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/recommendations/taste/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Выгрузка данных вкуса (JSON): ваши тайтлы с оценкой, сигналом, жанрами и тегами и редкость признаков в каталоге. Нужна, чтобы сверить и настроить подбор на ваших данных. */
        get: operations["get_recommendation_taste_export"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/referrals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Мой код приглашения и статистика приглашённых. */
        get: operations["get_referrals"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/schedule": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Расписание выхода серий по дням часового пояса пользователя: по тайтлам, которые он смотрит («Смотрю») или на которые подписан, либо по всему каталогу.
         *     Читается из собранного воркером, источники не опрашиваются; `approximate = true`, если расписание могло устареть или не собрано.
         *     18+ и скрытые тайтлы не возвращаются.
         */
        get: operations["get_schedule"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Заменить общие настройки: время дайджеста, тихие часы, общий выключатель уведомлений. */
        put: operations["put_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/speech": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_speech_status"];
        put?: never;
        /** Распознать запись без сохранения. Тело — PCM signed 16-bit little-endian, моно 16 кГц, без заголовка. */
        post: operations["transcribe_speech"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/me/usage/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Атомарно потребить лимит: счётчик растёт не выше предела (одна SQL-операция). Исчерпан: 429 `limit_exceeded`;
         *     фича выключена на тарифе: 403 `feature_disabled`.
         */
        post: operations["post_usage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/moderation/site-reviews/{id}/verdict": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Вынести вердикт по сайту. Первый вердикт окончательный: если по сайту уже решено, в ответе `changed = false` и действующее решение. */
        post: operations["put_site_verdict"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/by-charge/{charge_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Платёж по charge id (нужен боту-хабу, чтобы узнать пользователя для `refundStarPayment`). */
        get: operations["by_charge"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/invoices": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Счёт для тарифа: цена и срок определяются сервером; payload подписан HMAC и самодостаточен (пользователь, тариф,
         *     цена, срок годности, до 128 байт). Бот передаёт поля в `createInvoiceLink`.
         */
        post: operations["create_invoice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/pre-checkout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Решение по `pre_checkout_query`. Всегда 200 с решением; бот обязан ответить Telegram за 10 секунд. */
        post: operations["pre_checkout"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/refunds": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Регистрация возврата (сам `refundStarPayment` вызывает бот-хаб). Повтор безопасен. */
        post: operations["refund"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/subscription": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Текущая платная подписка пользователя и её charge id (для `editUserStarSubscription`). */
        get: operations["subscription"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/subscription/auto-renew": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Зафиксировать отмену или возобновление автопродления (после вызова Telegram или по апдейту `subscription`). Идемпотентно. */
        put: operations["auto_renew"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/payments/successful": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Запись успешного платежа Stars: одна транзакция (платёж + подписка + события). Идемпотентно по charge id.
         *     Платёж с неверной подписью сохраняется без выдачи доступа, ответ 422 `payment_invalid`.
         */
        post: operations["successful"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/ping": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Проверка связи бота с API (без пользователя). */
        get: operations["ping"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plans": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Активные тарифы с ценами и значениями фич: для витрины в боте-хабе. */
        get: operations["list_plans"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/appearance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Внешний вид сайта без входа (то же, что `/v1/site/appearance`): страница входа оформлена так же, как сайт. */
        get: operations["get_public_appearance"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/characters/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Персонаж: имена, описание и сэйю с другими ролями из каталога. */
        get: operations["get_public_character"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/csp-report": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Отчёт браузера о нарушении политики CSP: старый формат `report-uri` (`application/csp-report`) и Reporting API
         *     (`application/reports+json`). Без входа и без cookie. Ответ всегда `204`: отправителю нечего узнавать, даже при отказе лимита
         *     и испорченном теле. Тело — до 16 КБ.
         */
        post: operations["csp_report"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/franchises/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состав франшизы без входа: тайтлы каталога в порядке выхода, без отметок дневника. */
        get: operations["get_public_franchise"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/indexnow.txt": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Ключ IndexNow (`/indexnow.txt` на сайте): поисковик проверяет, что адреса прислал сам сайт. */
        get: operations["get_index_now_key"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/pages/character/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** HTML страницы персонажа для оболочки сайта (Caddy, `/character/*`): те же части, что у тайтла. Нет такого — пустой ответ. */
        get: operations["get_public_character_page"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/pages/home": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** HTML гостевой главной для оболочки сайта (Caddy, `/` без сессии): канонический адрес, превью и ссылки на популярные тайтлы. Части — через `<!--body-->`. */
        get: operations["get_public_home_page"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/pages/shelf": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** HTML полки каталога и расписания для оболочки сайта (Caddy): части — через `<!--body-->`. Нет такой полки — пустой ответ, как у страницы тайтла. */
        get: operations["get_public_shelf_page"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/pages/{media}/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * HTML страницы тайтла для оболочки сайта (Caddy `/anime/*` и `/manga/*`): `<head>`-часть, тело и разметка schema.org через `<!--body-->`. Нет тайтла — пустой ответ
         *     (Caddy тогда отвечает 404): ошибка подзапроса сломала бы шаблон.
         */
        get: operations["get_public_title_page"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/plans": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Тарифы витрины без входа: цены, срок и значения фич (те же, что `/v1/plans`). */
        get: operations["get_public_plans"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/schedule": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Неделя расписания по всему каталогу без входа, с понедельника: по московскому времени, на английском — по UTC. */
        get: operations["get_public_schedule"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/selection": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Подборка каталога без входа по жанрам и периоду выхода. По одним жанрам — лучшие по оценке, иначе — самые отслеживаемые; списком по 60. */
        get: operations["get_public_selection"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/shelf": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Полка каталога без входа: заголовок, вступление и тайтлы раздела, сезона или жанра. */
        get: operations["get_public_shelf"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/shelves": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Полки раздела каталога без входа: сезоны и жанры со своими страницами. */
        get: operations["get_public_shelves"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/sitemap.xml": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Карта сайта: список её файлов (`/sitemap-{section}-{number}.xml` на сайте). */
        get: operations["get_public_sitemap"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/sitemap/{section}/{number}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Файл карты сайта: страницы одного раздела. */
        get: operations["get_public_sitemap_file"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/sources": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Откуда у сайта данные: включённые сейчас источники с адресами. Для страницы «Источники данных». */
        get: operations["get_public_sources"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/popular": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Популярные тайтлы каталога для гостевой главной (до 12, по числу отслеживающих). */
        get: operations["get_public_popular"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Поиск по разделу каталога без входа: до 48 видимых тайтлов, только по базе — без обращений к внешним источникам.
         *     Лимит — 30 поисков в минуту с IP; одинаковые запросы отдаются из кеша.
         */
        get: operations["search_public_titles"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Карточка тайтла без входа: каталог и наша разметка, без записи дневника и личных настроек (`entry` всегда `null`). */
        get: operations["get_public_title"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/{id}/answers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Короткие ответы о тайтле: сколько серий и сезонов, когда продолжение, с чего начать. Только по данным каталога; чего не знаем, о том так и говорим или
         *     вопроса нет.
         */
        get: operations["get_public_title_answers"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/{id}/characters": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Главные герои аниме с именами и сэйю. Личного здесь нет, поэтому ручка одна и для вошедших. Пусто, пока список не загружен. */
        get: operations["get_public_title_characters"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/titles/{id}/similar": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** «С этим смотрят» без входа. */
        get: operations["get_public_title_similar"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/public/visit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Считаются ли посещения этого браузера и сколько дней хранятся. */
        get: operations["get_visit_choice"];
        /** Отказ от учёта: накопленное удаляется, отказ помнит cookie `__Host-visits`. `counted: true` снова включает учёт. */
        put: operations["put_visit_choice"];
        /**
         * События посещения: открытые страницы и время на них. Ответ всегда пустой; роботы, отказавшиеся и лишнее сверх лимита молча отбрасываются.
         *     Гостю ставится cookie `__Host-guest` со случайным номером, после входа она стирается.
         */
        post: operations["record_visit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/appearance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Внешний вид сайта, который выбрал администратор: праздник, сезон и разрешены ли сезонные эффекты. Применяет сайт; личный выбор пользователя
         *     (тема, свой сезон, свои эффекты) хранится на его устройстве и сильнее сезона, но не сильнее запрета эффектов.
         */
        get: operations["get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/channel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Последние посты канала и свежий утренний дайджест. */
        get: operations["site_channel"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/channel/{message_id}/titles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Тайтлы утреннего дайджеста с сериями дня и статусом в дневнике пользователя. */
        get: operations["site_digest_titles"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/news": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Новости. Полный текст и слайды доступны по slug через site/stories/{slug}. */
        get: operations["site_news"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/popular": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Популярное сегодня: что за сутки смотрели у нас (если зрителей достаточно), дальше — выходящее сейчас по числу зрителей в каталоге. */
        get: operations["site_popular"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/random": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Случайные тайтлы не из дневника; каждый запрос — новые. */
        get: operations["site_random"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/stories": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Опубликованные истории, сначала новые. */
        get: operations["site_stories"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/site/stories/{slug}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Открыть опубликованную историю или новость. */
        get: operations["site_story"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/support/answers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Кому передать сообщение команды: по топику, а без него — по сообщению, на которое ответили. */
        post: operations["support_recipient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/support/messages": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Человек пишет в поддержку: состояние разговора, его топик и сведения для карточки. Вызывается на каждое сообщение, здесь же лимит на их число. */
        post: operations["support_message"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/support/posts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Запомнить копию сообщения человека в топике: ответ на неё вернётся человеку цитатой. */
        post: operations["add_support_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/support/topic": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Запомнить топик, созданный для человека. */
        put: operations["put_support_topic"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/support/topics/{topic_id}/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Закрыть разговор, отметить человека как спам или вернуть его. */
        put: operations["put_support_status"];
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
        AcceptResult: {
            /** @description `false` — вы уже были друзьями, ничего не изменилось. */
            created: boolean;
            /** Format: int64 */
            link_id: number;
        };
        Achievement: {
            /** @description SVG в base64 без префикса. У скрытой награды только рамка; у награды с загруженной иконкой тоже только рамка, а сама картинка по `artwork_url`. */
            artwork: string;
            /** @description Картинка награды с загруженной иконкой: допишите `&size=` (128, 256, 512 или 1024). Кешируется надолго, ссылка меняется вместе с иконкой. */
            artwork_url?: string | null;
            /** @description Для закрытого секрета — нейтральный ключ `secret_<n>`. */
            code: string;
            /** Format: int64 */
            goal: number;
            /** @description Только для админки. null — автоматический расчёт. */
            granted?: boolean | null;
            /** @description Пока true, название, условие, прогресс и иллюстрация скрыты. */
            hidden: boolean;
            /** @description Намёк на награду, пока она закрыта (необязательный; после получения null). */
            hint?: string | null;
            mascot?: components["schemas"]["Mascot"] | null;
            metric: components["schemas"]["AchievementMetric"];
            /** Format: int64 */
            progress: number;
            rarity: components["schemas"]["AchievementRarity"];
            reveal?: components["schemas"]["SecretDetails"] | null;
            secret: boolean;
            unlocked: boolean;
            /**
             * Format: date-time
             * @description Когда расчёт впервые увидел условие выполненным; награда после этого не пропадает. У ручной выдачи — null.
             */
            unlocked_at?: string | null;
        };
        /** @enum {string} */
        AchievementMetric: "active_days" | "best_streak" | "active_months" | "completed_ecchi" | "completed_seasons" | "dropped_early" | "returned" | "planned_pile" | "completed_franchise" | "followed_advice" | "collected_awards" | "hidden";
        /** @enum {string} */
        AchievementRarity: "common" | "uncommon" | "rare" | "epic" | "legendary" | "mythic";
        Achievements: {
            items: components["schemas"]["Achievement"][];
            /** @description Маскот дня: его голосом звучат реплики наград (тот же, что ведёт утренний выпуск в канале). */
            mascot: components["schemas"]["Mascot"];
            timezone: string;
            /** Format: int32 */
            year?: number | null;
        };
        /** @enum {string} */
        AckAction: "open" | "unsubscribe";
        AckRequest: {
            action: components["schemas"]["AckAction"];
        };
        AckResult: {
            /** Format: int64 */
            title_id: number;
            /** @description Подписка снята этим вызовом (или уже была снята). */
            unsubscribed: boolean;
        };
        ActiveImport: {
            job?: components["schemas"]["ImportJob"] | null;
        };
        Activity: {
            /**
             * Format: int64
             * @description В скольких днях окна были действия.
             */
            active_days: number;
            /** @description Все дни окна по порядку, в том числе пустые: сетка недель (по 7, с понедельника) строится без пропусков. */
            days: components["schemas"]["ActivityDay"][];
            /**
             * Format: int64
             * @description Сколько серий отмечено в окне.
             */
            episodes: number;
            /**
             * Format: date
             * @description Понедельник первой недели окна.
             */
            from: string;
            streak: components["schemas"]["Streak"];
            /** @description Часовой пояс пользователя, по которому нарезаны дни. */
            timezone: string;
            /**
             * Format: date
             * @description Сегодня в часовом поясе пользователя.
             */
            to: string;
        };
        /** @description День карты: сколько серий отмечено (ноль — дня без действий; будущих дней нет). */
        ActivityDay: {
            /**
             * Format: date
             * @description День в часовом поясе пользователя.
             */
            date: string;
            /** Format: int64 */
            episodes: number;
        };
        AddAll: {
            /** @description Только основная история; по умолчанию — как в настройке пользователя `main_story_only`. */
            main_only?: boolean | null;
            status?: components["schemas"]["Status"] | null;
        };
        AddAllResult: {
            /**
             * Format: int64
             * @description Добавлено новых записей.
             */
            added: number;
            /**
             * Format: int64
             * @description Уже были в дневнике.
             */
            existing: number;
            /** @description Остановились, потому что исчерпан лимит записей тарифа (остальные не добавлены). */
            limit_reached: boolean;
            /**
             * Format: int64
             * @description Добавить нельзя: источник не разрешает хранить тайтл, нет надёжного соответствия, 18+ или скрыт.
             */
            skipped: number;
            /** @description Источник, у которого взят состав. */
            source: string;
        };
        AddFromSource: {
            /** @description Идентификатор тайтла у источника (из результата поиска). */
            external_id: string;
            /** @description Что добавляем; по умолчанию аниме. У источника номера аниме и манги пересекаются, поэтому вид надо назвать. */
            media?: components["schemas"]["MediaType"];
            note?: string | null;
            /**
             * Format: int32
             * @description Просмотрено серий; у манги — прочитано глав.
             */
            progress?: number | null;
            /**
             * Format: int32
             * @description Прочитано томов (только манга).
             */
            progress_volumes?: number | null;
            /** Format: int32 */
            rating?: number | null;
            /** @description Код источника из `GET /v1/catalog/sources`. */
            source: string;
            status?: components["schemas"]["Status"] | null;
        };
        /** @description Добавить состав франшизы, найденной в поиске по источнику (франшизы может не быть в каталоге). */
        AddFromSourceFranchise: {
            /** @description Идентификатор любого тайтла франшизы у источника. */
            external_id: string;
            /** @description Только основная история; по умолчанию — как в настройке пользователя `main_story_only`. */
            main_only?: boolean | null;
            /** @description Код источника из `GET /v1/catalog/sources`; у него должны быть франшизы. */
            source: string;
            status?: components["schemas"]["Status"] | null;
        };
        /** @description Состояние админского доступа у вошедшего на сайт администратора. */
        AdminStatus: {
            /** @description Уже есть действующая админская сессия. */
            elevated: boolean;
            /**
             * Format: int64
             * @description Сколько passkey зарегистрировано: с ключами сайт предлагает второй способ входа (passkey) рядом с подтверждением сессией.
             */
            passkeys: number;
        };
        AiAnswer: {
            /** Format: uuid */
            id: string;
            reply?: components["schemas"]["AiReply"] | null;
            status: components["schemas"]["AiAnswerStatus"];
        };
        /** @enum {string} */
        AiAnswerStatus: "pending" | "done" | "failed";
        AiAsk: {
            /** @description Последние ходы разговора (не больше 12 сообщений), старые первыми. */
            history?: components["schemas"]["AiTurn"][];
            /**
             * Format: uuid
             * @description Номер вопроса, его придумывает страница. Повтор с тем же номером (ответ на запрос потерялся) не тратит второй ход.
             */
            id: string;
            persona?: components["schemas"]["Mascot"] | null;
            /** @description Вопрос пользователя, до 1000 знаков. */
            text: string;
        };
        AiReply: {
            /** Format: int64 */
            latency_ms: number;
            /** @description Названные тайтлы, найденные в каталоге, в порядке ответа. */
            picks: components["schemas"]["TitleBrief"][];
            /** @description Вопрос не прошёл проверку: ответа на него нет, в истории его не присылают. Ход засчитан. */
            refused: boolean;
            /**
             * Format: int64
             * @description Сколько ходов осталось сегодня; `null` — без ограничения.
             */
            remaining?: number | null;
            /** @description Подпись пары «вопрос — ответ» для истории следующих вопросов; `null` у отказа. */
            seal?: string | null;
            /** @description Ответ маскота без служебной строки с названиями; при `refused` — отказ. */
            text: string;
        };
        /** @enum {string} */
        AiRole: "user" | "assistant";
        AiStatus: {
            /** @description Можно ли спрашивать: есть подключённая модель и фича тарифа включена. */
            available: boolean;
            /** Format: int64 */
            limit?: number | null;
            /** @description Сколько последних сообщений разговора принимает вопрос (`history`). */
            max_history: number;
            /** @description Предел длины вопроса в знаках. */
            max_text_chars: number;
            personas: components["schemas"]["Mascot"][];
            /** @description Почему недоступно: `plan` — нужен тариф с ИИ-подбором, `model` — не подключена ни одна модель; `null` — доступно. */
            reason?: string | null;
            /** Format: int64 */
            remaining?: number | null;
        };
        /** @description Прошлый ход разговора. */
        AiTurn: {
            role: components["schemas"]["AiRole"];
            /** @description Подпись из ответа (`seal`): у ответа маскота обязательна, без неё пара «вопрос — ответ» в разговор не попадает. */
            seal?: string | null;
            text: string;
        };
        /** @description Какие главы рассказало аниме. Данные MangaUpdates: показываем со ссылкой `url`. */
        AnimeCoverage: {
            /** @description Аниме местами расходится с мангой: сокращает, переставляет или придумывает своё. */
            differs: boolean;
            /** Format: double */
            from?: number | null;
            in_season?: components["schemas"]["InSeason"] | null;
            /**
             * Format: double
             * @description С какой главы читать дальше; `null` — аниме дошло до конца или глава неизвестна.
             */
            next?: number | null;
            /**
             * Format: double
             * @description Глава, на которой аниме остановилось; `null` — известен только том.
             */
            to?: number | null;
            /**
             * Format: int32
             * @description Сколько глав всего: у завершённой — итог, у выходящей — последняя известная.
             */
            total?: number | null;
            url?: string | null;
            /** Format: int32 */
            volume?: number | null;
        };
        /** @description Манга (манхва, ранобэ), по которой снято аниме. */
        AnimeSource: {
            coverage?: components["schemas"]["AnimeCoverage"] | null;
            /** @description Уже есть в дневнике пользователя. */
            in_diary: boolean;
            title: components["schemas"]["TitleBrief"];
        };
        Answer: {
            answer: string;
            question: string;
        };
        AnswerInvite: {
            answer: components["schemas"]["InviteAnswer"];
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
        /** @description Атрибуция, обязательная по условиям источника: данные для слоя отображения. */
        Attribution: {
            text?: string | null;
            url?: string | null;
        };
        AutoRenewRequest: {
            auto_renew: boolean;
            /** @description `user` (по умолчанию), `telegram` (апдейт `subscription` от Telegram), `renewal_failed`. */
            reason?: string | null;
        };
        BlockItem: {
            /**
             * Format: int64
             * @description Идентификатор блокировки (для снятия).
             */
            id: number;
            /** @description Имя заблокированного (его alias, иначе имя из хаба). */
            name: string;
            /** Format: date-time */
            since: string;
        };
        /** @enum {string} */
        BotEvent: "start" | "seen" | "blocked" | "unblocked" | "left";
        BotInfo: {
            /** @description Ссылка, открывающая миниапп бота (`https://t.me/<username>?startapp`); пусто, если миниапп не включён. */
            app_url?: string | null;
            code: string;
            description?: string | null;
            name: string;
            /** @description Ссылка `https://t.me/<username>` или пусто. */
            url?: string | null;
            /** @description Telegram username без @ (бот сообщает его сам при старте); пусто, если ещё не зарегистрировался. */
            username?: string | null;
        };
        /**
         * @description Можно ли боту дневника написать пользователю: уведомления приходят только тем, кто открывал бота и не блокировал его.
         * @enum {string}
         */
        BotReach: "ok" | "not_linked" | "never_started" | "blocked" | "left";
        BotState: {
            bot_code: string;
            /** @description Язык профиля: на нём бот и говорит. */
            language: string;
            /** Format: date-time */
            last_seen_at?: string | null;
            /** @description `active`, `blocked` или `left`: можно ли писать пользователю от имени этого бота. */
            status: string;
        };
        BotStateRequest: {
            /** Format: int64 */
            chat_id?: number | null;
            /** @description Имя пользователя в Telegram (имя и фамилия): так его видят друзья, если он не задал своё. Обновляется при каждом обращении. */
            display_name?: string | null;
            event: components["schemas"]["BotEvent"];
            /** @description Telegram username пользователя (без @), чтобы обновить его в identities. */
            username?: string | null;
        };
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
        /** @description Полка каталога; у страницы раздела нет ни `kind`, ни `slug`. */
        CatalogShelf: {
            /** @description Франшиза: с чего начать, что пропустить, сколько времени займёт. У остальных полок поля нет. */
            answers?: components["schemas"]["Answer"][];
            /** @description Деление франшизы на основное и дополнительное частью угадано по виду: источник ещё не сообщил связи. Страница обязана это сказать. */
            approximate: boolean;
            /** @description Короткая подпись рядом: «87 премьер», «1420 тайтлов». */
            caption?: string | null;
            items: components["schemas"]["ShelfTitle"][];
            kind?: components["schemas"]["ShelfKind"] | null;
            /** @description «Фэнтези», «Зима 2027», «Каталог». */
            name: string;
            slug?: string | null;
            /** @description Заголовок страницы. */
            title: string;
            /**
             * Format: int64
             * @description Сколько тайтлов в списке; остальные догружает подборка с `offset`.
             */
            total: number;
        };
        ChannelFeed: {
            digest?: components["schemas"]["ChannelPost"] | null;
            /**
             * Format: int32
             * @description Номер для следующей страницы; пусто — постов больше нет.
             */
            next?: number | null;
            posts: components["schemas"]["ChannelPost"][];
        };
        ChannelPost: {
            author?: components["schemas"]["Mascot"] | null;
            /**
             * Format: int32
             * @description Номер сообщения в канале.
             */
            id: number;
            /** Format: date-time */
            posted_at: string;
            reaction?: components["schemas"]["Reaction"] | null;
            rubric?: components["schemas"]["EditorialRubric"] | null;
            /** @description Простой текст, абзацы разделены пустой строкой. */
            text: string;
            title?: string | null;
            /** @description Тайтлы поста, которые есть в каталоге. */
            titles: components["schemas"]["TitleBrief"][];
            /** @description Ссылка на пост в Telegram. */
            url: string;
        };
        ChannelRemoval: {
            /** Format: int32 */
            message_id: number;
            /**
             * Format: int32
             * @description Опрос, отправленный вслед за постом.
             */
            poll_id?: number | null;
        };
        /** @description Пост, который человек написал или поправил в канале. */
        ChannelSeen: {
            /** @description У поста есть кнопки: проверять его нельзя, проверка бы их стёрла. */
            buttons: boolean;
            /** Format: int32 */
            message_id: number;
            /** Format: date-time */
            posted_at: string;
            text: string;
        };
        /** @description Обмен с ботом: что он узнал о канале и что ему сделать дальше. */
        ChannelSync: {
            /** Format: int64 */
            channel: number;
            /** @description Выдать следующую порцию. */
            claim?: boolean;
            /** @description Этих постов в канале больше нет. */
            gone?: number[];
            /** @description Эти посты Telegram удалить не разрешил. */
            refused?: number[];
            seen?: components["schemas"]["ChannelSeen"][];
            /** @description Имя публичного канала без `@`; пустая строка — канал закрытый. */
            username?: string | null;
        };
        ChannelWork: {
            /** @description Проверить, на месте ли посты. */
            check: number[];
            /** @description Удалить из канала. */
            remove: components["schemas"]["ChannelRemoval"][];
        };
        CharacterBrief: {
            /** Format: int64 */
            id: number;
            image_url?: string | null;
            name: string;
            /** @description Слово для адреса страницы `/character/{id}-{slug}`; пусто — адрес из одного номера. */
            slug: string;
            /** @description Японская озвучка этого аниме; состава аниме не знаем — все голоса героя. Пусто — не знаем никого. */
            voices: components["schemas"]["VoiceBrief"][];
        };
        CharacterCard: {
            /** @description Часто раскрывает сюжет: показываем только по нажатию. Есть только по-русски. */
            description?: string | null;
            /** Format: int64 */
            id: number;
            image_url?: string | null;
            name: string;
            name_ja?: string | null;
            /** @description Имя латиницей. */
            name_orig: string;
            /** @description Слово для адреса страницы `/character/{id}-{slug}`; пусто — адрес из одного номера. */
            slug: string;
            /** @description Аниме, где это главный герой, популярные первыми. Хотя бы одно есть всегда. */
            titles: components["schemas"]["TitleBrief"][];
            voices: components["schemas"]["CharacterVoice"][];
        };
        CharacterVoice: {
            /** Format: int64 */
            id: number;
            image_url?: string | null;
            name: string;
            name_ja?: string | null;
            /** @description Другие главные роли, популярные первыми. */
            roles: components["schemas"]["VoiceRole"][];
            /** @description В каких аниме из `titles` персонажа звучит именно этот голос. Пусто — не знаем или голос у персонажа один. */
            title_ids: number[];
        };
        CodeBody: {
            code: string;
        };
        /** @description Доступ к командам дневника и их границы. */
        CommandAccess: {
            /** @description Языки грамматики. */
            languages: components["schemas"]["CommandLang"][];
            /** @description Маскот дня: он говорит в окне команд. */
            mascot: components["schemas"]["Mascot"];
            max_chars: number;
            max_options: number;
            max_rows: number;
            /** Format: int32 */
            requests_per_minute: number;
            /** @description Показывать ли микрофон. Ввод текстом доступен всегда. */
            voice: boolean;
        };
        /** @enum {string} */
        CommandAction: "patch" | "create" | "create_from_source";
        /** @enum {string} */
        CommandChange: "progress" | "status" | "rating";
        /** @enum {string} */
        CommandChoice: "start_zero" | "skip" | "delta" | "total" | "aired" | "complete" | "episode" | "rating" | "start_watching";
        CommandDraft: {
            field?: components["schemas"]["CommandField"] | null;
            /** @description Строка или вопрос, к которым относится реплика без названия. */
            focus?: string | null;
            /**
             * Format: int32
             * @description Последний номер строки, который окно уже показывало, в том числе у сохранённых: новые строки получат следующие.
             */
            last_id?: number | null;
            questions?: components["schemas"]["DraftQuestion"][];
            rows?: components["schemas"]["DraftRow"][];
        };
        /** @description Правка без разбора фразы: ровно одна из форм `select`, `set`, `query`, `choice` с `id` строки или вопроса либо `refresh` без `id`. */
        CommandEdit: {
            choice?: components["schemas"]["CommandChoice"] | null;
            id?: string | null;
            /** @description Уточнённое название; намерение сохраняется. */
            query?: string | null;
            /** @description Пересчёт без изменений. */
            refresh?: boolean;
            select?: components["schemas"]["CommandTarget"] | null;
            set?: components["schemas"]["CommandIntent"] | null;
            /**
             * Format: int32
             * @description Год к `query`.
             */
            year?: number | null;
        };
        /** @enum {string} */
        CommandField: "delta" | "progress" | "rating";
        /** @description Что сделать с записью. Нет поля — не менять. */
        CommandIntent: {
            /**
             * Format: int32
             * @description «Посмотрел N серий», пока тайтл не выбран: прибавка это или итог, зависит от записи. Бывает только у вопросов.
             */
            count?: number | null;
            /**
             * Format: int32
             * @description Прибавить серий. Вместе с `progress` не бывает.
             */
            delta?: number | null;
            /**
             * Format: int32
             * @description Номер серии.
             */
            progress?: number | null;
            /**
             * Format: int32
             * @description `null` — снять оценку. Значение вне 1–10 приходит вместе с `issue: rating_range`.
             */
            rating?: number | null;
            status?: components["schemas"]["Status"] | null;
        };
        /** @enum {string} */
        CommandIssue: "progress_above_ceiling" | "progress_negative" | "rating_range" | "rating_on_planned" | "planned_with_progress" | "stale_entry" | "not_in_diary" | "source_planned_only";
        /** @enum {string} */
        CommandLang: "ru" | "en";
        /** @enum {string} */
        CommandNotice: "cancelled" | "press_save" | "kept";
        /** @description Вариант вопроса; он же выбранный тайтл. */
        CommandOption: {
            display_name: string;
            /** Format: int32 */
            episodes_total?: number | null;
            image_url?: string | null;
            in_diary?: components["schemas"]["Status"] | null;
            /** Format: int32 */
            part?: number | null;
            /** Format: int32 */
            progress?: number | null;
            /** Format: int32 */
            season?: number | null;
            /** Format: int64 */
            title_id: number;
            /** Format: int32 */
            year?: number | null;
        };
        CommandPatch: {
            /** Format: int32 */
            progress?: number | null;
            /** Format: int32 */
            rating?: number | null;
            status?: components["schemas"]["Status"] | null;
        };
        /** @description Черновик целиком. В дневнике ничего не изменилось. */
        CommandPreview: {
            notice?: components["schemas"]["CommandNotice"] | null;
            questions: components["schemas"]["CommandQuestion"][];
            rows: components["schemas"]["CommandRow"][];
            unparsed: components["schemas"]["CommandUnparsed"][];
        };
        CommandQuestion: {
            choices: components["schemas"]["CommandChoice"][];
            code: components["schemas"]["CommandQuestionCode"];
            id: string;
            intent: components["schemas"]["CommandIntent"];
            /** @description Подошло больше, чем показано: предложить уточнить год. */
            more: boolean;
            options: components["schemas"]["CommandOption"][];
            /** @description Название, как его сказали. */
            query?: string | null;
            rows: string[];
            /** Format: int32 */
            value?: number | null;
        };
        /** @enum {string} */
        CommandQuestionCode: "choose_title" | "choose_season" | "choose_part" | "not_found" | "rating_target" | "row_target" | "start_from_zero" | "delta_or_total" | "ongoing_end" | "episode_or_rating" | "rating_needs_status";
        CommandRow: {
            action: components["schemas"]["CommandAction"];
            after?: components["schemas"]["CommandValues"] | null;
            before?: components["schemas"]["CommandValues"] | null;
            /**
             * Format: int32
             * @description До какой серии можно отметить; `null` — неизвестно.
             */
            ceiling?: number | null;
            /** @description Пусто — «Уже так». */
            changed: components["schemas"]["CommandChange"][];
            /** @description Дата начала или завершения сотрётся. */
            dates_reset: boolean;
            display_name: string;
            /** Format: int32 */
            episodes_total?: number | null;
            external_id?: string | null;
            /** @description Уникален в окне и хранит порядок упоминания. */
            id: string;
            image_url?: string | null;
            included: boolean;
            intent: components["schemas"]["CommandIntent"];
            issue?: components["schemas"]["CommandIssue"] | null;
            /** Format: int32 */
            part?: number | null;
            patch?: components["schemas"]["CommandPatch"] | null;
            /** Format: int32 */
            season?: number | null;
            /** @description Вместе с `external_id` — только у `create_from_source`. */
            source?: string | null;
            /** Format: int64 */
            title_id?: number | null;
            /** Format: date-time */
            updated_at?: string | null;
            /** Format: int32 */
            year?: number | null;
        };
        /** @description Тайтл каталога (`title_id`) либо запись источника (`source` и `external_id`). */
        CommandTarget: {
            external_id?: string | null;
            source?: string | null;
            /** Format: int64 */
            title_id?: number | null;
        };
        /** @description Фрагмент последней фразы: полуинтервал в кодовых точках. */
        CommandUnparsed: {
            code: components["schemas"]["CommandUnparsedCode"];
            end: number;
            start: number;
        };
        /** @enum {string} */
        CommandUnparsedCode: "unclear" | "negated" | "unsupported_delete" | "unsupported_manga" | "unsupported_bulk" | "unsupported_note" | "too_many" | "no_title" | "no_action" | "shared_rating";
        CommandValues: {
            /** Format: int32 */
            progress: number;
            /** Format: int32 */
            rating?: number | null;
            status: components["schemas"]["Status"];
        };
        /** @description Продолжение тайтла из дневника. */
        Continuation: {
            /** @description Тайтл дневника, продолжением которого он является. */
            after: components["schemas"]["TitleBrief"];
            /** @description Решение опирается на догадку по виду тайтла: у части франшизы признака «побочная история» ещё нет. */
            approximate: boolean;
            /** @description Предыдущая часть ещё смотрится или отложена (иначе досмотрена). */
            in_progress: boolean;
            /**
             * Format: date-time
             * @description Когда выйдет следующая серия (только у идущих).
             */
            next_episode_at?: string | null;
            /** @description Предлагаемый тайтл (следующая часть основной истории). */
            title: components["schemas"]["TitleBrief"];
        };
        Continuations: {
            /** @description Свежие сверху: по последнему действию пользователя с предыдущей частью. */
            items: components["schemas"]["Continuation"][];
        };
        CreateEntry: {
            note?: string | null;
            /** Format: int32 */
            progress?: number | null;
            /**
             * Format: int32
             * @description Прочитано томов (только манга).
             */
            progress_volumes?: number | null;
            /** Format: int32 */
            rating?: number | null;
            status?: components["schemas"]["Status"] | null;
            /** Format: int64 */
            title_id: number;
        };
        CreateInvite: {
            /**
             * Format: int32
             * @description Срок действия, суток: 1..30 (по умолчанию 7).
             */
            days?: number | null;
            /**
             * Format: int32
             * @description Сколько человек может воспользоваться: 1..10 (по умолчанию 1).
             */
            max_uses?: number | null;
        };
        CreateResult: {
            /** @description `false`, если запись по этому тайтлу уже была (возвращена существующая без изменений). */
            created: boolean;
            entry: components["schemas"]["Entry"];
        };
        DiaryFacets: {
            /** @description Самые частые жанры среди записей пользователя (18+ жанры и скрытые тайтлы не считаются); выбранный жанр присутствует всегда. */
            genres: components["schemas"]["GenreFacet"][];
            /**
             * Format: int64
             * @description Сколько всего видимых записей с учётом статуса (для «Все жанры»).
             */
            total: number;
        };
        /** @description Франшиза в списке: несколько записей пользователя одной франшизы каталога. */
        DiaryFranchise: {
            /**
             * Format: double
             * @description Средняя оценка пользователя по оценённым записям франшизы (все статусы, не только подходящие под фильтр), одна цифра после запятой;
             *     пусто, если ни одна запись не оценена.
             */
            avg_rating?: number | null;
            /**
             * Format: int64
             * @description Из них завершено.
             */
            completed_count: number;
            /**
             * Format: int64
             * @description Сколько записей пользователя в этой франшизе (все статусы).
             */
            entries_count: number;
            /**
             * Format: int64
             * @description Идентификатор франшизы каталога.
             */
            id: number;
            /** @description Название — у первого по выходу сезона франшизы в каталоге. */
            name: string;
            poster_url?: string | null;
            /**
             * Format: date-time
             * @description Когда менялась последняя из записей, подходящих под фильтр списка.
             */
            updated_at: string;
        };
        DiaryPlayer: {
            iframe_url: string;
            /** Format: int32 */
            season: number;
            /** Format: int64 */
            title_id: number;
        };
        DiarySettings: {
            /** @description Группировать сезоны одной франшизы в списке дневника (по умолчанию да). */
            group_franchises: boolean;
            /** @description Публичность списка (флаг хранится; публичных страниц пока нет). */
            list_public: boolean;
            /**
             * @description Во франшизах только основная история: состав и «добавить весь состав» берут ТВ-сериалы и фильмы цепочки продолжений, без побочных историй,
             *     спешлов, пересказов, клипов и саундтреков (по умолчанию нет).
             */
            main_story_only: boolean;
            /** @description Уведомления о новых сериях (флаг хранится; уведомления пока не отправляются). */
            notify_new_episodes: boolean;
            /** @description Источник, чьи названия, постер и описание пользователь предпочитает; `null` — по общему приоритету каталога. */
            preferred_source?: string | null;
            /** Format: date-time */
            updated_at?: string | null;
        };
        DigestReply: {
            accepted: boolean;
            task?: components["schemas"]["DigestTask"] | null;
        };
        DigestRequest: {
            action: string;
            /** Format: int64 */
            channel: number;
            /** Format: int64 */
            id: number;
            /**
             * Format: int32
             * @description Сообщение Telegram; 0 — операция не подтверждена.
             */
            message_id: number;
            /** @description Telegram точно не выполнил операцию: повтор не создаст дубль. */
            refused?: boolean;
        };
        DigestTask: {
            author: string;
            caption: string;
            cover_base64?: string | null;
            date_label: string;
            /** Format: int64 */
            id: number;
            markdown?: string | null;
            /** Format: int32 */
            message_id: number;
            state: string;
        };
        /** @description Тайтл дня: несколько серий одного тайтла собраны вместе. */
        DigestTitle: {
            /** @description Эфир уже прошёл. */
            aired: boolean;
            /**
             * Format: date-time
             * @description Время первого эфира; пусто — известен только день.
             */
            at?: string | null;
            /** @description Хотя бы одна из этих серий уже есть с русской озвучкой. */
            dub: boolean;
            /** @description Серии этого дня по возрастанию (бывают дробными: 12.5). */
            episodes: number[];
            finale: boolean;
            premiere: boolean;
            status?: components["schemas"]["Status"] | null;
            title: components["schemas"]["TitleBrief"];
        };
        DigestTitles: {
            /** Format: date */
            day: string;
            /** @description В порядке эфира; тайтлы без точного времени — последними. */
            titles: components["schemas"]["DigestTitle"][];
        };
        /** @description Скрытый тайтл в списке «Скрытое». */
        Dismissed: {
            /** Format: date-time */
            dismissed_at: string;
            title: components["schemas"]["TitleBrief"];
        };
        DismissedList: {
            items: components["schemas"]["Dismissed"][];
        };
        DraftOption: {
            /** Format: int64 */
            title_id: number;
        };
        DraftQuestion: {
            code: components["schemas"]["CommandQuestionCode"];
            id: string;
            intent: components["schemas"]["CommandIntent"];
            more?: boolean;
            /** @description Показанные варианты в том же порядке. */
            options?: components["schemas"]["DraftOption"][];
            query?: string | null;
            rows?: string[];
            /** Format: int32 */
            value?: number | null;
        };
        DraftRow: {
            before?: components["schemas"]["CommandValues"] | null;
            external_id?: string | null;
            id: string;
            /** @description Строка не исключена из сохранения. */
            included: boolean;
            intent: components["schemas"]["CommandIntent"];
            source?: string | null;
            /** Format: int64 */
            title_id?: number | null;
            /** Format: date-time */
            updated_at?: string | null;
        };
        DubSubscribeResult: {
            /** @description `true` — подписка создана сейчас, `false` — уже была. */
            created: boolean;
            subscription: components["schemas"]["DubSubscription"];
        };
        DubSubscription: {
            /** Format: date-time */
            subscribed_at: string;
            title: components["schemas"]["TitleBrief"];
        };
        DubSubscriptions: {
            items: components["schemas"]["DubSubscription"][];
            /**
             * Format: int64
             * @description Предел подписок по тарифу; пусто — без предела.
             */
            limit?: number | null;
            /** Format: int64 */
            remaining?: number | null;
            /** Format: int64 */
            used: number;
        };
        /**
         * @description Выбор человека.
         * @enum {string}
         */
        Dubs: "auto" | "ru" | "none";
        EditorialAccepted: {
            accepted: boolean;
        };
        /** @description Опрос, который бот отправляет вслед за постом. */
        EditorialPoll: {
            options: string[];
            question: string;
        };
        EditorialReply: {
            accepted: boolean;
            task?: components["schemas"]["EditorialTask"] | null;
        };
        EditorialRequest: {
            action: string;
            /** Format: int64 */
            actor: number;
            /** Format: int64 */
            channel: number;
            /** Format: int64 */
            id: number;
            /**
             * Format: int32
             * @description Сообщение Telegram; 0 — отправка не подтверждена.
             */
            message_id: number;
            note: string;
            /**
             * Format: int32
             * @description Сообщение с опросом, отправленное вслед за постом.
             */
            poll_id?: number | null;
            /** @description Telegram точно не принял сообщение: повтор не создаст дубль. */
            refused?: boolean;
            /** Format: int32 */
            revision: number;
        };
        /** @enum {string} */
        EditorialRubric: "binge" | "details" | "focus" | "hidden" | "manga_after" | "manga_chapters" | "manga_details" | "manga_hidden" | "manga_microscope" | "manga_news" | "manga_note" | "manga_recap" | "manga_thoughts" | "manga_weekend" | "microscope" | "news" | "note" | "recap" | "thoughts" | "weekend";
        /** @enum {string} */
        EditorialState: "queued" | "preparing" | "failed" | "ready" | "testing" | "tested" | "reviewing" | "waiting" | "approved" | "publish_ready" | "publishing" | "published" | "uncertain" | "rejected" | "superseded" | "expired";
        EditorialTask: {
            /** @description Необязательные кнопки превью: `rewrite`, `reselect`. */
            actions: string[];
            /** @description Выйдет сам: кнопка «По расписанию» не нужна. */
            auto: boolean;
            cover_base64: string;
            /** @description Справка модератору отдельным сообщением под превью: факты с цитатами и пост коллеги, на который отвечает автор. В канал не идёт. */
            evidence?: string | null;
            /** Format: int64 */
            id: number;
            markdown: string;
            poll?: components["schemas"]["EditorialPoll"] | null;
            /**
             * Format: int32
             * @description Пост канала, на который отвечает публикация.
             */
            reply_to?: number | null;
            /** Format: int32 */
            revision: number;
            rubric: components["schemas"]["EditorialRubric"];
            /** @description Слайды карусели после обложки (`slide1`, `slide2`…); пусто — обычный пост. */
            slides_base64: string[];
            state: components["schemas"]["EditorialState"];
            topic: string;
        };
        EditorialTopicRequest: {
            /**
             * Format: int64
             * @description Telegram id администратора чата модерации.
             */
            actor: number;
            approve: boolean;
            /** Format: int64 */
            channel: number;
            /** Format: int64 */
            id: number;
        };
        EditorialVotes: {
            /** Format: int64 */
            channel: number;
            /**
             * Format: int64
             * @description Пост «Мыслей вслух».
             */
            id: number;
            /** @description Голоса по вариантам в порядке опроса. */
            votes: number[];
        };
        Entitlements: {
            features: components["schemas"]["FeatureState"][];
            plan: components["schemas"]["PlanState"];
        };
        Entry: {
            advised_by?: components["schemas"]["Mascot"] | null;
            /** @description Истинно только в ответе на запрос, который перевёл запись в `completed` (бот предлагает оценку). */
            completed_now: boolean;
            /** Format: date-time */
            finished_at?: string | null;
            /**
             * Format: int32
             * @description Манга: первые столько глав знакомы только по аниме и прочитанными не считаются. Поля нет — таких глав нет.
             */
            known_chapters?: number | null;
            note?: string | null;
            /**
             * Format: int32
             * @description Просмотрено серий; у манги — прочитано глав.
             */
            progress: number;
            /**
             * Format: int32
             * @description Прочитано томов; поля нет — это аниме.
             */
            progress_volumes?: number | null;
            /** Format: int32 */
            rating?: number | null;
            /** Format: date-time */
            started_at?: string | null;
            status: components["schemas"]["Status"];
            title: components["schemas"]["TitleBrief"];
            /** Format: date-time */
            updated_at: string;
        };
        /** @description Запись дневника пользователя (без тайтла: тайтл приходит рядом). */
        EntryData: {
            advised_by?: components["schemas"]["Mascot"] | null;
            /** Format: date-time */
            finished_at?: string | null;
            /**
             * Format: int32
             * @description Манга: первые столько глав знакомы только по аниме и прочитанными не считаются. Поля нет — таких глав нет.
             */
            known_chapters?: number | null;
            /** @description До 1000 символов. */
            note?: string | null;
            /**
             * Format: int32
             * @description На какой серии (у манги — главе) пользователь остановился.
             */
            progress: number;
            /**
             * Format: int32
             * @description Прочитано томов; поля нет — это аниме.
             */
            progress_volumes?: number | null;
            /**
             * Format: int32
             * @description 1..10; `null`, если не оценено. У `planned` оценки не бывает.
             */
            rating?: number | null;
            /** Format: date-time */
            started_at?: string | null;
            status: components["schemas"]["Status"];
            /** Format: date-time */
            updated_at: string;
        };
        /** @description Соседи записи по франшизе для кнопок «Пред» и «След»: только записи дневника этого пользователя в порядке выхода. */
        EntryNeighbors: {
            /**
             * Format: int32
             * @description Номер этой записи среди записей пользователя во франшизе (с 1); 0 — тайтл не во франшизе или записи нет.
             */
            index: number;
            /**
             * Format: int64
             * @description Следующая по выходу запись пользователя в той же франшизе.
             */
            next_title_id?: number | null;
            /**
             * Format: int64
             * @description Предыдущая по выходу запись пользователя в той же франшизе.
             */
            prev_title_id?: number | null;
            /**
             * @description Тайтлы всех записей пользователя во франшизе в порядке выхода (`title_ids[index - 1]` — эта запись): по ним открывается переход сразу
             *     на нужный номер. Пусто, пока записей меньше двух.
             */
            title_ids: number[];
            /**
             * Format: int32
             * @description Сколько записей пользователя во франшизе; 0 — тайтл не во франшизе. Соседей нет, пока записей меньше двух.
             */
            total: number;
        };
        EntryPage: {
            items: components["schemas"]["Entry"][];
            /** @description Курсор следующей страницы; пусто на последней. Непрозрачная строка: передавайте как есть. */
            next_cursor?: string | null;
        };
        ExportEntry: {
            /** @description Признаки: жанры (`g<id>`) и теги каталога (`isekai`, `fanservice:high`). */
            features: string[];
            /**
             * Format: int64
             * @description Франшиза каталога (сезоны одной франшизы вкус считает один раз); у тайтла без франшизы пусто.
             */
            franchise?: number | null;
            name: string;
            /** Format: int32 */
            rating?: number | null;
            /**
             * Format: double
             * @description Сигнал вкуса по вашей шкале, −1…1.
             */
            signal: number;
            status: string;
            /** Format: int64 */
            title_id: number;
        };
        ExportFeature: {
            feature: string;
            /**
             * Format: int64
             * @description Сколько видимых тайтлов каталога несёт признак.
             */
            titles: number;
        };
        ExportGenre: {
            feature: string;
            name: string;
        };
        Facets: {
            /** @description Жанры, у которых есть видимые тайтлы; самые частые первыми. */
            genres: components["schemas"]["GenreOption"][];
            /** @description Виды тайтлов каталога (`tv`, `movie`, `ova`…). */
            kinds: string[];
            /** @description Независимые переключатели настроения в порядке показа; подписи — у клиента. */
            moods: components["schemas"]["Mood"][];
            /**
             * Format: int64
             * @description Сколько видимых тайтлов размечено тегами и сколько всего: охват разметки.
             */
            tagged_titles: number;
            /** @description Теги каталога в порядке словаря; пусто, пока каталог не размечен. */
            tags: components["schemas"]["TagOption"][];
            /** @description Тон (R15): взаимоисключающие «полегче» и «помрачнее»; клиент показывает их одной шкалой с положением «как обычно». */
            tones: components["schemas"]["Mood"][];
            /** Format: int64 */
            visible_titles: number;
            /** Format: int32 */
            year_max?: number | null;
            /** Format: int32 */
            year_min?: number | null;
        };
        FeatureState: {
            description?: string | null;
            enabled: boolean;
            key: string;
            /** @description `flag` или `limit`. */
            kind: string;
            /**
             * Format: int64
             * @description Предел лимитной фичи; пусто = безлимит (если `enabled`).
             */
            limit?: number | null;
            /** @description `none`, `day`, `month`: как сбрасывается счётчик. */
            period: string;
            /**
             * Format: date
             * @description Начало текущего периода в часовом поясе пользователя (у `period = none` фиксированная дата 1970-01-01).
             */
            period_start?: string | null;
            /**
             * Format: int64
             * @description Сколько осталось; пусто = безлимит или не лимитная фича.
             */
            remaining?: number | null;
            /**
             * Format: int64
             * @description Израсходовано в текущем периоде (только у лимитных).
             */
            used?: number | null;
        };
        /** @description Включённые функции, от которых зависят пункты меню и настройки. Приходят вместе с профилем: его клиент запрашивает первым, и меню рисуется сразу целиком. */
        Features: {
            /** @description «Что за аниме»: поиск по кадру. */
            identify: boolean;
            recommendations: boolean;
            /** @description Распознавание речи в браузере: можно ли установить модель и диктовать без сервера. */
            speech_device: boolean;
        };
        FeedItem: {
            event: components["schemas"]["FriendEvent"];
            /** @description Тайтл уже есть в вашем дневнике. */
            in_diary: boolean;
            /** Format: int64 */
            link_id: number;
            /** @description Имя друга: его alias, иначе имя из хаба. */
            name: string;
        };
        FoundTitles: {
            items: components["schemas"]["TitleBrief"][];
        };
        /** @description Франшиза в строке фильтра. */
        FranchiseChip: {
            /**
             * Format: int64
             * @description Сколько записей пользователя в этой франшизе (все статусы).
             */
            entries_count: number;
            /**
             * Format: int64
             * @description Идентификатор франшизы каталога (по нему открывается экран франшизы).
             */
            id: number;
            /**
             * Format: int64
             * @description Сколько из них нужного статуса (`status` запроса); без статуса равно `entries_count`. Ноль — вкладка этой франшизы пуста.
             */
            matching_count: number;
            name: string;
        };
        FranchiseChips: {
            /** @description По названию, без учёта регистра. */
            items: components["schemas"]["FranchiseChip"][];
        };
        /**
         * @description Результаты страницы, сгруппированные по франшизам: для режима «по франшизам». Группа — тайтлы страницы с одним `group_key`;
         *     тайтл без франшизы — группа из одного тайтла (`group_key = null`). Порядок — по первому появлению на странице.
         */
        FranchiseGroup: {
            external_id: string;
            /**
             * Format: int64
             * @description Франшиза каталога, если искали в каталоге: состав открывается по ней.
             */
            franchise_id?: number | null;
            group_key?: string | null;
            /**
             * Format: int64
             * @description Сколько из них уже в дневнике.
             */
            in_diary: number;
            /**
             * @description Принадлежность к франшизе неизвестна, пока не запросишь состав: источник не кладёт ключ франшизы в результаты поиска (AniLiberty),
             *     но состав по этому тайтлу отдаёт. Для источников с ключом в поиске (Shikimori) `false`: нет `group_key` — франшизы нет.
             */
            lookup: boolean;
            /** @description Название группы: название для показа первого (самого подходящего) тайтла группы. */
            name: string;
            /** @description Источник и идентификатор тайтла, по которому открывать франшизу (`GET /v1/catalog/source-franchise`). */
            source: string;
            /**
             * Format: int64
             * @description id тайтла в каталоге, если он там уже есть.
             */
            title_id?: number | null;
            /**
             * Format: int64
             * @description Сколько тайтлов страницы вошло в группу.
             */
            titles: number;
        };
        /** @description Предложение применить выбор ко всей франшизе тайтла. */
        FranchiseOffer: {
            /**
             * Format: int64
             * @description Франшиза каталога.
             */
            id: number;
            /**
             * Format: int64
             * @description Сколько ДРУГИХ видимых тайтлов франшизы можно переключить на этот источник (выбор у них ещё не такой). Данных источника у части из них
             *     может не быть: при применении API попробует подтянуть их, а у кого не вышло — оставит общие.
             */
            titles: number;
        };
        FranchisePage: {
            attribution?: components["schemas"]["Attribution"] | null;
            has_more: boolean;
            /**
             * Format: int64
             * @description Сколько участников состава (с учётом фильтра) уже в дневнике пользователя.
             */
            in_diary: number;
            /** @description Участники страницы в порядке выхода, в том же формате, что и результаты поиска. */
            items: components["schemas"]["SourceHit"][];
            /** @description Участники состава (с учётом фильтра) по видам, по убыванию числа. */
            kinds: components["schemas"]["KindCount"][];
            /** @description Применён фильтр «только основная история» (запрос `main_only` или настройка пользователя `main_story_only`). */
            main_only: boolean;
            /** @description Название франшизы: своё у источника (AniLiberty, Annict), иначе основной тайтл (первый ТВ-сериал). */
            name?: string | null;
            /** Format: int64 */
            page: number;
            /** Format: int64 */
            retry_after_secs?: number | null;
            retryable: boolean;
            /**
             * Format: int64
             * @description Сколько в составе побочных историй (спешлы, пересказы, клипы, спин-оффы…) независимо от фильтра: при `main_only` они скрыты.
             */
            side_total: number;
            source: string;
            /** @description Итог: `ok`, `empty` (франшизы нет или все участники скрыты), `unavailable`, `rate_limited`. */
            status: components["schemas"]["SearchStatus"];
            /**
             * Format: int64
             * @description Сколько участников в составе (без скрытых 18+; при `main_only` — только основная история).
             */
            total: number;
            /**
             * Format: int32
             * @description Годы первого и последнего выхода среди участников состава (с учётом фильтра), если известны.
             */
            year_from?: number | null;
            /** Format: int32 */
            year_to?: number | null;
        };
        FranchiseSourceResult: {
            /**
             * Format: int64
             * @description Сколько тайтлов остались без данных этого источника (он их не знает или недоступен): у них показаны общие данные.
             */
            missing: number;
            /**
             * Format: int64
             * @description Сколько тайтлов франшизы теперь используют этот источник (включая те, где он уже был выбран).
             */
            updated: number;
        };
        /** @description Тайтл франшизы каталога с отметкой дневника пользователя. */
        FranchiseTitle: {
            /** Format: int32 */
            episodes_total?: number | null;
            /** Format: int64 */
            id: number;
            kind?: string | null;
            name: string;
            poster_url?: string | null;
            /** Format: int32 */
            progress?: number | null;
            /** @description Часть адреса страницы тайтла после id. */
            slug: string;
            status?: components["schemas"]["Status"] | null;
            /** Format: int32 */
            year?: number | null;
        };
        /** @description Экран франшизы: тайтлы каталога в порядке выхода с отметками дневника и записи пользователя. */
        FranchiseView: {
            /** @description Для части тайтлов признака от источника нет (источник со связями ещё не отвечал), они отнесены по виду: ТВ-сериал и фильм — основные. */
            approximate: boolean;
            /** @description Записи пользователя в этой франшизе (те же тайтлы, что в `titles` со статусом) в порядке выхода. */
            entries: components["schemas"]["Entry"][];
            /**
             * Format: int64
             * @description Сколько побочных тайтлов каталога скрыто фильтром.
             */
            hidden: number;
            /** Format: int64 */
            id: number;
            /**
             * @description Применён фильтр «только основная история»: из `titles` убраны побочные тайтлы, которых нет в дневнике.
             *     Фильтр не зависит от того, отвечает ли источник: признак хранится в каталоге.
             */
            main_only: boolean;
            /** @description Название первого по выходу сезона. */
            name: string;
            /** @description Слово адреса открытой страницы с порядком просмотра (`/anime/franchise/{page}`); поля нет — страницы у франшизы нет. */
            page?: string | null;
            /** @description Все видимые тайтлы франшизы в каталоге в порядке выхода; `status` задан у тех, что в дневнике. */
            titles: components["schemas"]["FranchiseTitle"][];
            /**
             * Format: int64
             * @description Сколько тайтлов показано (при `main_only` — основной истории и записей пользователя).
             */
            titles_total: number;
        };
        FriendDiary: {
            /** @description Что друг разрешил вам смотреть: `none`, `list`, `ratings`, `history`. При `none` записей и счётчиков нет. */
            access: components["schemas"]["Level"];
            /** @description Сколько у друга записей в каждом статусе (для вкладок; не зависит от фильтра `status`). При `none` — нули. */
            counts: components["schemas"]["StatusCounts"];
            items: components["schemas"]["FriendEntry"][];
            /** @description Курсор следующей страницы; пусто на последней. */
            next_cursor?: string | null;
        };
        FriendEntry: {
            /**
             * Format: int32
             * @description Серия, у манги — глава.
             */
            progress: number;
            /**
             * Format: int32
             * @description Прочитано томов; только у манги.
             */
            progress_volumes?: number | null;
            /**
             * Format: int32
             * @description Оценка друга: только если он выдал уровень `ratings` или выше; иначе поля нет в ответе.
             */
            rating?: number | null;
            status: components["schemas"]["Status"];
            title: components["schemas"]["TitleBrief"];
            /** Format: date-time */
            updated_at: string;
        };
        FriendEvent: {
            /** Format: date-time */
            at: string;
            /** @description Только разрешённые поля события (`status`, `progress`, `from`, `to`); заметки и служебные флаги не отдаются. */
            data: unknown;
            /** @description `added`, `status`, `progress`, `rating`. */
            kind: string;
            title: components["schemas"]["TitleBrief"];
        };
        FriendHistory: {
            access: components["schemas"]["Level"];
            items: components["schemas"]["FriendEvent"][];
            next_cursor?: string | null;
        };
        /** @description Друг в списке. Идентификатор — только `link_id`; Telegram-данных и сведений о ботах нет. */
        FriendItem: {
            /** @description Принимаю ли я от него рекомендации. */
            accept_shares: boolean;
            /** @description Что я показываю этому другу сейчас: личная настройка, иначе мой общий уровень. */
            i_show: components["schemas"]["Level"];
            /** @description `true` — уровень для этого друга задан лично (выше общего); `false` — действует мой общий уровень. */
            i_show_custom: boolean;
            /** Format: int64 */
            link_id: number;
            /** @description Как человек называется у друзей: его alias, иначе имя из хаба. */
            name: string;
            /** Format: date-time */
            since: string;
            /** @description Что он показывает мне (`none` — мне закрыто): его личная настройка для меня, иначе его общий уровень. */
            they_show: components["schemas"]["Level"];
        };
        FriendList: {
            items: components["schemas"]["FriendItem"][];
            /**
             * Format: int64
             * @description Предел числа друзей по тарифу; пусто — без предела.
             */
            limit?: number | null;
            /** Format: int64 */
            used: number;
        };
        FriendNow: {
            /**
             * Format: date-time
             * @description Последняя отметка в дневнике; поля нет, если друг не открыл вам ленту.
             */
            last_active?: string | null;
            /** Format: int64 */
            link_id: number;
            /** @description Что друг смотрит и читает сейчас, последнее отмеченное первым; пусто, если нечего показать или он это скрыл. */
            watching: components["schemas"]["ProfileWatching"][];
        };
        FriendSettings: {
            /** @description Принимать рекомендации тайтлов от друзей (общий выключатель; по каждому другу — в `PUT /me/friends/{link}/prefs`). */
            accept_shares: boolean;
            /** @description Как вас видят друзья; `null` — показывается имя из хаба. */
            alias?: string | null;
            /** @description Что вы показываете всем друзьям по умолчанию. Личная настройка для конкретного друга выше общей; по умолчанию `none`. */
            default_level: components["schemas"]["Level"];
        };
        FriendsFeed: {
            items: components["schemas"]["FeedItem"][];
            /** @description Курсор следующей страницы; пусто на последней. */
            next_cursor?: string | null;
        };
        /** @description Только друзья, открывшие вам дневник (уровень `list` и выше). */
        FriendsNow: {
            items: components["schemas"]["FriendNow"][];
        };
        GenreCount: {
            /** Format: int64 */
            count: number;
            /**
             * Format: int64
             * @description Идентификатор жанра каталога: по нему открывается список дневника с фильтром `genre_id`.
             */
            id: number;
            name: string;
        };
        GenreFacet: {
            /**
             * Format: int64
             * @description Сколько тайтлов пользователя (с учётом выбранного статуса) в этом жанре.
             */
            count: number;
            /** Format: int64 */
            id: number;
            name: string;
        };
        /** @enum {string} */
        GenreGroup: "genre" | "audience" | "theme";
        GenreOption: {
            /** Format: int64 */
            id: number;
            name: string;
        };
        /** @description Строка сгруппированного списка: либо запись, либо франшиза (ровно одно из полей). */
        GroupedItem: {
            entry?: components["schemas"]["Entry"] | null;
            franchise?: components["schemas"]["DiaryFranchise"] | null;
        };
        GroupedPage: {
            items: components["schemas"]["GroupedItem"][];
            /** @description Курсор следующей страницы; пусто на последней. Непрозрачная строка: передавайте как есть. */
            next_cursor?: string | null;
        };
        Health: {
            /** @description Всегда `ok`: процесс жив. */
            status: string;
        };
        HitName: {
            /** @description `main` — основное на языке источника, `orig` — оригинальное (ромадзи), `synonym`. */
            kind: string;
            /** @description Код языка (`ru`, `en`, `ja`), если источник его указал. */
            lang?: string | null;
            name: string;
        };
        IdentifyItem: {
            /**
             * Format: int64
             * @description Секунда сцены в серии.
             */
            at_seconds?: number | null;
            /** @description `sure` — уверенно, `maybe` — возможно. */
            confidence: string;
            /** @description Серия (текстом: бывают «OVA» и дробные номера). */
            episode?: string | null;
            /** @description Название у поискового сервиса (запасное, если тайтла нет в каталоге). */
            name: string;
            /**
             * Format: double
             * @description Совпадение сцены с кадром, 0…1.
             */
            similarity: number;
            title?: components["schemas"]["TitleBrief"] | null;
        };
        IdentifyResponse: {
            /** @description Кадр был обрезан на устройстве (убраны подписи и интерфейс плеера). */
            cropped: boolean;
            items: components["schemas"]["IdentifyItem"][];
            /** @description `found`, `ambiguous` (два тайтла почти равны), `not_found`. */
            status: string;
        };
        IdentifyStatus: {
            /**
             * Format: int64
             * @description Сколько осталось сегодня.
             */
            left: number;
            /**
             * Format: int64
             * @description Наибольший размер кадра, байт.
             */
            max_bytes: number;
            /**
             * Format: int64
             * @description Поисков по кадру в сутки на пользователя.
             */
            per_day: number;
        };
        ImportJob: {
            /** Format: int32 */
            added: number;
            /** Format: date-time */
            created_at: string;
            /** @description Код ошибки у `failed`: `profile_not_found`, `profile_private`, `empty_list`, `<источник>_unavailable` (`shikimori_unavailable`, `anilist_unavailable`, `mal_unavailable`, `kitsu_unavailable`, `yummyanime_unavailable`), `source_unsupported`, `internal_error` (сбой у нас); у импорта из файла (`source = file`) ещё `file_not_mal_xml`, `file_not_anime`, `file_too_big`. */
            error?: string | null;
            /** Format: date-time */
            finished_at?: string | null;
            /** Format: uuid */
            id: string;
            /** @description Чей список: `anime` или `manga`. У файла раздел определяется по нему самому. */
            media: components["schemas"]["MediaType"];
            /**
             * Format: int32
             * @description Нет в каталоге и на Shikimori.
             */
            not_found: number;
            /**
             * Format: int32
             * @description Не поместились в лимит записей тарифа: импорт остановился на лимите.
             */
            over_limit: number;
            /**
             * Format: int32
             * @description Обработано тайтлов (добавлено, пропущено, 18+, не найдено, не поместилось).
             */
            processed: number;
            /**
             * Format: int32
             * @description Уже были в дневнике: не перезаписываются.
             */
            skipped: number;
            /**
             * Format: int32
             * @description 18+ пропущены.
             */
            skipped_adult: number;
            source: string;
            /** @description `queued`, `running`, `done`, `failed`. */
            status: string;
            /**
             * Format: int32
             * @description Тайтлов в списке пользователя (известно, когда список загружен).
             */
            total: number;
            username: string;
        };
        /** @description То же место, но со счётом глав внутри сезонов: так их нумеруют у части манхвы и сам источник, и читалки. */
        InSeason: {
            from?: components["schemas"]["SeasonPlace"] | null;
            next?: components["schemas"]["SeasonPlace"] | null;
            to: components["schemas"]["SeasonPlace"];
        };
        IncomingShare: {
            /** Format: date-time */
            created_at: string;
            /** @description Кто прислал (его alias, иначе имя из хаба). */
            from_name: string;
            /** Format: int64 */
            id: number;
            title: components["schemas"]["TitleBrief"];
        };
        /** @enum {string} */
        InviteAnswer: "continue" | "start" | "later";
        InviteAnswered: {
            entry?: components["schemas"]["Entry"] | null;
            /** @description Ответ маскота и запись о манге; пусто после «не сейчас». */
            line?: string | null;
            mascot?: components["schemas"]["Mascot"] | null;
        };
        InviteCreated: {
            /** @description Код приглашения: показывается только сейчас. В ссылке `…?start=inv_<код>`. */
            code: string;
            /** Format: date-time */
            expires_at: string;
            /** Format: int64 */
            id: number;
            /** Format: int32 */
            max_uses: number;
        };
        InviteItem: {
            /** @description Приглашение ещё можно принять (не отозвано, не истекло, есть свободные использования). */
            active: boolean;
            /** Format: date-time */
            expires_at: string;
            /** Format: int64 */
            id: number;
            /** Format: int32 */
            max_uses: number;
            /** Format: int32 */
            uses: number;
        };
        InvitePreview: {
            /** @description Кто приглашает (его alias, иначе имя из хаба). */
            inviter_name: string;
        };
        Invoice: {
            /**
             * Format: int64
             * @description Цена в Stars: единственная позиция счёта.
             */
            amount: number;
            currency: string;
            /** Format: date-time */
            expires_at: string;
            /** @description `subscription` (автопродление Stars) или `one_time`. */
            mode: string;
            /** @description Подписанный payload (до 128 байт): передать в `createInvoiceLink` как есть. */
            payload: string;
            /** Format: int32 */
            period_days?: number | null;
            plan_code: string;
            plan_name: string;
            /**
             * Format: int64
             * @description Для `createInvoiceLink`: 2592000 (30 дней), пусто у разовой покупки.
             */
            subscription_period?: number | null;
        };
        InvoiceRequest: {
            plan_code: string;
        };
        /** @description Сколько участников состава данного вида. */
        KindCount: {
            /** Format: int64 */
            count: number;
            kind?: string | null;
        };
        /**
         * @description Язык открытых страниц.
         * @enum {string}
         */
        Lang: "ru" | "en";
        /** @description Последняя официально вышедшая глава на английском. */
        LatestChapter: {
            /**
             * Format: date-time
             * @description Когда источник её записал.
             */
            at: string;
            /**
             * Format: double
             * @description Номер; дробный у дополнительных глав (57.5).
             */
            number: number;
            /** @description Страница серии на MangaUpdates: источник данных обязательно показываем со ссылкой. */
            url?: string | null;
        };
        /**
         * @description Что владелец показывает другу. Уровни вложены: каждый следующий включает предыдущие. Заметки не показываются никогда.
         * @enum {string}
         */
        Level: "none" | "list" | "ratings" | "history";
        ListView: {
            /**
             * Format: int64
             * @description Жанр каталога; `null` — все жанры.
             */
            genre_id?: number | null;
            /**
             * Format: int32
             * @description Своя оценка записей, 1..10; `null` или отсутствует — любые.
             */
            rating?: number | null;
            /** @description Сортировка (по умолчанию `recent`). */
            sort: components["schemas"]["Sort"];
            status?: components["schemas"]["Status"] | null;
            /** @description Только отслеживаемые тайтлы (есть подписка на выход серий или озвучки); по умолчанию — все. */
            tracked?: boolean;
        };
        /** @description Привязанный способ входа. */
        Login: {
            /** Format: date-time */
            linked_at: string;
            /** @description `telegram`, `google` или `discord`. */
            provider: string;
            /** @description Можно ли отвязать: не Telegram и не единственный способ входа. */
            removable: boolean;
            /** @description Имя в этом сервисе, если известно. */
            username?: string | null;
        };
        /** @description Сервисы, через которые сейчас можно войти, кроме Telegram. */
        LoginProviders: {
            items: components["schemas"]["Provider"][];
        };
        /** @description Что есть только у манги. */
        MangaBrief: {
            /**
             * Format: int32
             * @description Глав всего; пусто — неизвестно (обычно у выходящей).
             */
            chapters_total?: number | null;
            /** Format: int32 */
            volumes_total?: number | null;
        };
        MangaInvite: {
            /** @description Аниме разошлось с первоисточником: главным стоит предложить чтение с начала. */
            from_start: boolean;
            line: string;
            /**
             * Format: int64
             * @description К какой манге зовёт: первая в `adapted_from`.
             */
            manga_id: number;
            mascot: components["schemas"]["Mascot"];
            /**
             * Format: double
             * @description С какой главы предлагает читать; `null` — известен только том, остаётся добавить мангу и читать с начала.
             */
            next?: number | null;
        };
        /**
         * @description Маскот.
         * @enum {string}
         */
        Mascot: "aya" | "rei" | "yuki" | "kai";
        /** @description Текст маскота о тайтле. */
        MascotOpinion: {
            mascot: components["schemas"]["Mascot"];
            text: string;
        };
        /** @description Характерный для истории тег кандидата. У тегов-уровней `bucket` — `low` (0–1) или `high` (2–3): клиент подписывает её сам. */
        MatchedTag: {
            bucket?: string | null;
            key: string;
            ru: string;
        };
        /**
         * @description Что за произведение: колонка `media_type` каталога.
         * @enum {string}
         */
        MediaType: "anime" | "manga";
        /** @description Что получится после слияния. Показываем до подтверждения: отменить слияние нельзя. */
        MergePreview: {
            /** @description Аккаунт, который вольётся в него и исчезнет. */
            join: components["schemas"]["MergeSide"];
            /** @description Аккаунт, который останется: его имя, настройки и друзья сохранятся. */
            keep: components["schemas"]["MergeSide"];
            /**
             * Format: int64
             * @description Тайтлов, которые есть в обоих дневниках: останется запись с большим прогрессом.
             */
            shared: number;
        };
        /** @description Один из двух аккаунтов глазами человека. */
        MergeSide: {
            /**
             * Format: int64
             * @description Тайтлов в дневнике.
             */
            entries: number;
            /** @description Способы входа: `telegram`, `google`, `discord`. */
            logins: string[];
            name?: string | null;
        };
        /** @description Данные запуска миниаппа, как их передал Telegram. */
        MiniAppLoginBody: {
            /** @description Строка `initData` целиком: подпись покрывает все её поля. */
            init_data: string;
        };
        /** @description Точка динамики: сколько серий отмечено и сколько тайтлов завершено за календарный месяц (UTC) по журналу дневника. */
        MonthPoint: {
            /** Format: int64 */
            completed: number;
            /** Format: int64 */
            episodes: number;
            /** @description `YYYY-MM`. */
            month: string;
        };
        /**
         * @description Настроение подбора.
         * @enum {string}
         */
        Mood: "light" | "dark" | "romance" | "action" | "deep";
        NamesSaved: {
            /**
             * Format: int64
             * @description Сколько имён записано (чужие, известные и пустые пропускаются).
             */
            saved: number;
        };
        /** @description Настройки времени уведомления пользователя. */
        NotifySettings: {
            /** @description Дойдёт ли уведомление: по состоянию пользователя у бота дневника (`hub.user_bots`). Сайт показывает плашку «Откройте бота», если не `ok`. */
            bot_reachable: components["schemas"]["BotReach"];
            /** @description Тариф позволяет выбирать время (Pro). У остальных всегда `default_lead_minutes`. */
            custom_lead_allowed: boolean;
            /** Format: int32 */
            default_lead_minutes: number;
            /**
             * Format: int32
             * @description За сколько минут до выхода серии придёт уведомление сейчас (0 — в момент выхода).
             */
            lead_minutes: number;
            /**
             * Format: int32
             * @description Наибольшее допустимое значение (минуты).
             */
            max_lead_minutes: number;
        };
        /** @description Что сервис вернул в адресе. */
        OauthFinishBody: {
            /** @description Одноразовый код сервиса. */
            code: string;
            /** @description Метка из адреса возврата: должна совпасть с cookie `__Host-oauth`. */
            state: string;
        };
        OauthStart: {
            /** @description Страница подтверждения сервиса: браузер уходит на неё в этой же вкладке. */
            url: string;
        };
        OauthStartBody: {
            /** @description Язык страницы: достаётся новому аккаунту. */
            language?: components["schemas"]["Lang"];
            /** @description Привязать к аккаунту, в который уже вошли, а не войти. */
            link?: boolean;
        };
        /** @description Отложенный тайтл. */
        OnHoldItem: {
            /**
             * Format: date-time
             * @description Когда запись последний раз менялась (когда отложили).
             */
            held_at: string;
            /**
             * Format: int32
             * @description Сколько серий уже просмотрено.
             */
            progress: number;
            title: components["schemas"]["TitleBrief"];
        };
        OnHoldTitles: {
            items: components["schemas"]["OnHoldItem"][];
        };
        /** @description Ответ `navigator.credentials.get`, поля в base64url. */
        PasskeyLoginBody: {
            authenticator_data: string;
            client_data_json: string;
            id: string;
            signature: string;
        };
        /** @description Параметры для `navigator.credentials.create` / `.get`: поля — как в WebAuthn JSON, двоичные значения в base64url. */
        PasskeyOptions: {
            options: Record<string, never>;
        };
        /** @description Изменение записи: абсолютные значения. Отсутствующее поле не меняется; `null` у `rating` и `note` очищает. */
        PatchEntry: {
            /**
             * Format: date-time
             * @description Версия записи (`updated_at`), которую видел человек. Запись с тех пор изменилась — `409`, ничего не сохранено. Без поля версия не проверяется.
             */
            expected_updated_at?: string | null;
            note?: string | null;
            /**
             * Format: int32
             * @description На какой серии (у манги — главе) пользователь остановился (целевое значение, а не «+1»).
             */
            progress?: number | null;
            /**
             * Format: int32
             * @description Прочитано томов (только манга); из главы не выводится.
             */
            progress_volumes?: number | null;
            /** Format: int32 */
            rating?: number | null;
            status?: components["schemas"]["Status"] | null;
        };
        PatchProfile: {
            display_name?: string | null;
            dubs?: components["schemas"]["Dubs"] | null;
            language?: string | null;
            /** @description Название IANA; проверяется по базе часовых поясов Postgres, сохраняется в каноническом написании. */
            timezone?: string | null;
        };
        PaymentLookup: {
            /** Format: int64 */
            amount: number;
            /** Format: date-time */
            created_at: string;
            currency: string;
            /** Format: int64 */
            payment_id: number;
            status: string;
            /** Format: int64 */
            subscription_id?: number | null;
            /**
             * Format: int64
             * @description Telegram id пользователя (нужен для `refundStarPayment`); пусто, если пользователь удалён.
             */
            telegram_id?: number | null;
        };
        PaymentSubscription: {
            /**
             * @description Charge id платежей подписки, от нового к старому: для `editUserStarSubscription`. Какой именно принимает Telegram
             *     (первый или любой), документация не уточняет, поэтому бот пробует по порядку.
             */
            charge_ids: string[];
            subscription: components["schemas"]["SubscriptionInfo"];
        };
        /** @enum {string} */
        Period: "all" | "year" | "month";
        PersonProfile: {
            /** @description Что человек разрешил вам смотреть: `none`, `list`, `ratings`, `history` (у своего — `history`). */
            access: components["schemas"]["Level"];
            achievements?: components["schemas"]["Shelf"] | null;
            activity: components["schemas"]["FriendEvent"][];
            favorites: components["schemas"]["ProfileFavorite"][];
            genres: components["schemas"]["ProfileGenre"][];
            /** @description Свой профиль (виден целиком). */
            is_self: boolean;
            /**
             * Format: date-time
             * @description С какого времени человек на сайте.
             */
            member_since: string;
            /**
             * Format: int64
             * @description Общих друзей с вами: только у чужого профиля.
             */
            mutual_friends?: number | null;
            /** @description Имя у друзей: его alias, иначе имя из Telegram, иначе «Без имени». */
            name: string;
            /** @description Платный тариф: только у своего профиля. */
            pro?: boolean | null;
            stats?: components["schemas"]["ProfileStats"] | null;
            watching: components["schemas"]["ProfileWatching"][];
        };
        PlanFeature: {
            description?: string | null;
            enabled: boolean;
            key: string;
            kind: string;
            /**
             * Format: int64
             * @description Предел; пусто = безлимит (если `enabled`).
             */
            limit?: number | null;
            period: string;
        };
        PlanInfo: {
            code: string;
            features: components["schemas"]["PlanFeature"][];
            name: string;
            /**
             * Format: int32
             * @description Пусто = бессрочный.
             */
            period_days?: number | null;
            /** Format: int32 */
            price_stars: number;
            /** Format: int32 */
            rank: number;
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
        Pong: {
            pong: boolean;
            /** @description Права токена: `bot`, `payments`, `admin`. */
            scopes: string[];
            /** @description Имя сервиса по `X-Service-Token`. */
            service: string;
        };
        PopularTitle: {
            status?: components["schemas"]["Status"] | null;
            title: components["schemas"]["TitleBrief"];
            /**
             * Format: int64
             * @description Сколько человек отмечали серии за последние сутки; пусто — слишком мало, чтобы называть число.
             */
            watchers?: number | null;
        };
        PopularTitles: {
            items: components["schemas"]["TitleBrief"][];
        };
        PopularToday: {
            items: components["schemas"]["PopularTitle"][];
        };
        PreCheckoutDecision: {
            ok: boolean;
            /**
             * @description Причина отказа: `payload_invalid`, `user_mismatch`, `plan_unavailable`, `currency_mismatch`, `amount_mismatch`,
             *     `payload_expired`, `price_changed`, `already_subscribed`.
             */
            reason?: string | null;
            /** @description Платёж распознан как автопродление существующей подписки. */
            renewal: boolean;
        };
        PreCheckoutRequest: {
            currency: string;
            payload: string;
            /** Format: int64 */
            total_amount: number;
        };
        /**
         * @description Что выбрано для конкретного друга: уровень или «как у всех».
         * @enum {string}
         */
        PrefLevel: "none" | "list" | "ratings" | "history" | "inherit";
        /** @description Фраза или правка карточки. Ровно одно из `text` и `edit`. */
        PreviewCommand: {
            draft?: components["schemas"]["CommandDraft"] | null;
            edit?: components["schemas"]["CommandEdit"] | null;
            /** @description Язык грамматики. Названия приходят на языке профиля. */
            lang: components["schemas"]["CommandLang"];
            /** @description 1–500 символов. */
            text?: string | null;
        };
        /** @description Тело ошибки. */
        Problem: {
            /**
             * @description Машинный код: `unauthorized`, `forbidden`, `invalid_payload`, `not_found`, `feature_disabled`,
             *     `limit_exceeded`, `rate_limited`, `login_rejected`, `source_unavailable`, `conflict`, `already_subscribed`, `payment_invalid`, `internal`.
             */
            code: string;
            detail: string;
            /** @description Доп. данные по коду: для `limit_exceeded` — `limit`, `used`; для `feature_disabled` — `feature`; для `login_rejected` — `reason`. */
            extra?: unknown;
            request_id?: string | null;
            /** Format: int32 */
            status: number;
            title: string;
            /** @description Ссылка-идентификатор типа ошибки. */
            type: string;
        };
        Profile: {
            /** Format: date-time */
            created_at: string;
            display_name?: string | null;
            /** @description Русская озвучка: выбор человека. */
            dubs: components["schemas"]["Dubs"];
            features: components["schemas"]["Features"];
            language: string;
            /** @description Код приглашения; в ссылке бота-хаба: `?start=ref_<код>`. */
            referral_code: string;
            /** @description Что из выбора следует: предлагать ли её сейчас. */
            ru_dubs: boolean;
            settings: components["schemas"]["Settings"];
            /** @description Остальное, что нужно первому экрану сайта; есть только при `start=true`. */
            start?: components["schemas"]["Start"];
            status: string;
            /** @description Название IANA, например `Europe/Moscow`. */
            timezone: string;
            /** Format: int64 */
            user_id: number;
        };
        ProfileFavorite: {
            /** Format: int32 */
            rating: number;
            title: components["schemas"]["TitleBrief"];
        };
        ProfileGenre: {
            name: string;
            /**
             * Format: int64
             * @description Доля от самого частого жанра, 1…100.
             */
            percent: number;
        };
        ProfileSettings: {
            /** @description Полка достижений. */
            show_achievements: boolean;
            /** @description Последняя активность (с уровня друзей `history`). */
            show_activity: boolean;
            /** @description Любимое (с уровня друзей `ratings`). */
            show_favorites: boolean;
            show_genres: boolean;
            /** @description Число общих друзей. */
            show_mutual: boolean;
            /** @description Итоги дневника. */
            show_stats: boolean;
            /** @description «Смотрит сейчас». */
            show_watching: boolean;
        };
        ProfileStats: {
            /** Format: double */
            average_rating?: number | null;
            /** Format: int64 */
            completed: number;
            /**
             * Format: int64
             * @description Отмеченных серий всего; у манги — глав.
             */
            episodes: number;
            /**
             * Format: int64
             * @description Оценённых тайтлов и средняя оценка (только с уровня `ratings`).
             */
            rated?: number | null;
            /**
             * Format: int64
             * @description Тайтлов в дневнике (видимых).
             */
            titles: number;
            /** Format: int64 */
            watching: number;
        };
        ProfileWatching: {
            /** Format: int32 */
            progress: number;
            title: components["schemas"]["TitleBrief"];
        };
        /**
         * @description Сервис, через который можно войти. Код совпадает с `hub.identities.provider`.
         * @enum {string}
         */
        Provider: "google" | "discord";
        PublicSource: {
            code: string;
            name: string;
            /** @description Главная страница источника; пусто — адреса не знаем. */
            url?: string | null;
        };
        /** @description Неделя календаря, с понедельника. */
        PublicWeek: {
            /**
             * Format: date
             * @description Понедельники самой ранней и самой поздней открытой недели.
             */
            first: string;
            /** Format: date */
            last: string;
            schedule: components["schemas"]["Schedule"];
        };
        PutDiarySettings: {
            /** @description Отсутствует — не меняется. */
            group_franchises?: boolean | null;
            list_public: boolean;
            /** @description Отсутствует — не меняется. */
            main_story_only?: boolean | null;
            notify_new_episodes: boolean;
            /** @description Код источника из `GET /v1/catalog/sources` (допущенный политикой). Пустая строка сбрасывает на общий приоритет; отсутствует — не меняется. */
            preferred_source?: string | null;
        };
        PutFriendSettings: {
            accept_shares: boolean;
            /** @description Имя для друзей, 1..32 символа; пустая строка или отсутствие сбрасывает на имя из хаба. */
            alias?: string | null;
            default_level?: components["schemas"]["Level"] | null;
        };
        PutNames: {
            items: components["schemas"]["TelegramName"][];
        };
        PutNotifySettings: {
            /** @description Время текстом: «3ч», «1ч34м», «час 25», «1 час 25 минут», «45 минут», «0» — в момент выхода. Разбор делает API. */
            lead?: string | null;
            /**
             * Format: int32
             * @description То же числом минут (0..=180). Нужно ровно одно из полей `lead` и `lead_minutes`.
             */
            lead_minutes?: number | null;
        };
        PutPrefs: {
            /** @description Принимать ли от него рекомендации; отсутствует — не менять. */
            accept_shares?: boolean | null;
            level?: components["schemas"]["PrefLevel"] | null;
        };
        /** @description Частичное изменение: отсутствующее поле не меняется. */
        PutProfileSettings: {
            show_achievements?: boolean | null;
            show_activity?: boolean | null;
            show_favorites?: boolean | null;
            show_genres?: boolean | null;
            show_mutual?: boolean | null;
            show_stats?: boolean | null;
            show_watching?: boolean | null;
        };
        PutSettings: {
            digest_time: string;
            notifications_enabled: boolean;
            quiet_from?: string | null;
            quiet_to?: string | null;
        };
        PutSubscription: {
            /** @description Добавлять в уведомление абзац об озвучке (если время известно); отсутствует — не менять. */
            with_dub?: boolean | null;
        };
        PutSupportStatus: {
            status: components["schemas"]["SupportStatus"];
        };
        PutSupportTopic: {
            /** Format: int64 */
            topic_id: number;
        };
        PutTitleSource: {
            /** @description Код допущенного источника; `null` или пусто — сбросить выбор для этого тайтла (снова действует общий). */
            source?: string | null;
        };
        PutVerdict: {
            /**
             * Format: int64
             * @description Telegram id админа, нажавшего кнопку (для журнала аудита). Права админа бот модерации проверяет сам.
             */
            moderator_telegram_id: number;
            verdict: components["schemas"]["Verdict"];
        };
        PutWatchLink: {
            /** @description Адрес сайта или страницы; схему можно опустить. */
            url: string;
        };
        RandomTitles: {
            items: components["schemas"]["TitleBrief"][];
        };
        Reaction: {
            author: components["schemas"]["Mascot"];
            text: string;
        };
        Ready: {
            database: boolean;
            redis: boolean;
            /** @description `ok` или `degraded`. */
            status: string;
        };
        /** @description Рекомендованный тайтл. «Почему» отдаётся фактами (совпавшие жанры, оценка, продолжение чего), а текст собирает клиент через i18n. */
        Recommendation: {
            after?: components["schemas"]["TitleBrief"] | null;
            /** @description Решение опиралось на догадку по виду тайтла (у части франшизы признак «побочная» ещё неизвестен). */
            approximate: boolean;
            /** @description Жанры тайтла. */
            genres: string[];
            /** @description Для продолжения: предыдущая часть ещё смотрится или отложена. */
            in_progress: boolean;
            /** @description Из них любимые у пользователя (по его оценкам), самые весомые первыми. */
            matched_genres: string[];
            /** @description Из его тегов любимые у пользователя (по его оценкам), самые весомые первыми. */
            matched_tags: components["schemas"]["MatchedTag"][];
            /** @description Манга: аниме вашего дневника с той же историей (обычно экранизация). */
            original_of?: string | null;
            /** @description Любимые тайтлы вашего дневника, на которые он больше всего похож (по жанрам и редким тегам); пусто, если похожих нет. */
            similar_to: string[];
            /** @description Краткий сюжет из каталога. */
            synopsis?: string | null;
            tag: components["schemas"]["Tag"];
            /** @description Теги каталога (R10): флаги и заметные уровни; пусто, если тайтл ещё не размечен. */
            tags: components["schemas"]["TagBadge"][];
            title: components["schemas"]["TitleBrief"];
            /** @description «С этим смотрят»: тайтл вашего дневника, вместе с которым его чаще смотрят на Shikimori (если этот сигнал заметно поднял карточку). */
            watched_with?: string | null;
        };
        Recommendations: {
            items: components["schemas"]["Recommendation"][];
            /** Format: int64 */
            offset: number;
            /**
             * Format: int64
             * @description Сколько подходящего вообще есть в рамках фильтров (после правил дневника): размер пула.
             */
            pool: number;
            /** @description Есть ли у пользователя профиль вкуса (оценки и жанры); без него порядок только по оценке и популярности. */
            profile_ready: boolean;
            /** @description Пул считан не весь: в каталоге по фильтрам больше `MAX_CANDIDATES` тайтлов (берутся лучшие по оценке). */
            truncated: boolean;
            /**
             * Format: int64
             * @description Задан фильтр по тегам: сколько тайтлов в остальных рамках не показано из-за отсутствия разметки (`null` — фильтра по тегам нет).
             */
            untagged_hidden?: number | null;
        };
        RecordedPayment: {
            /** @description Платёж сохранён без выдачи доступа: `bad_signature`, `malformed_payload`, `user_mismatch`, `currency_mismatch`, `unknown_plan`. */
            anomaly?: string | null;
            /** @description Тот же платёж уже был записан: ничего не изменилось, результат прежний. */
            duplicate: boolean;
            /** Format: int64 */
            payment_id: number;
            /** @description Это автопродление существующей подписки. */
            renewal: boolean;
            subscription?: components["schemas"]["SubscriptionInfo"] | null;
        };
        ReferralInfo: {
            code: string;
            /**
             * Format: int64
             * @description Сколько из приглашённых хотя бы раз оплатили.
             */
            invited_paid: number;
            /** Format: int64 */
            invited_total: number;
            reward: components["schemas"]["RewardInfo"];
            /** @description Параметр `/start` для ссылки на бота-хаба: `https://t.me/<хаб>?start=<start_param>`. */
            start_param: string;
        };
        RefundRequest: {
            reason?: string | null;
            telegram_payment_charge_id: string;
        };
        RefundResult: {
            /** @description Возврат этого платежа уже был зарегистрирован: ничего не изменилось. */
            already_refunded: boolean;
            /** Format: int64 */
            payment_id: number;
            /**
             * Format: int64
             * @description Подписка, отозванная возвратом.
             */
            subscription_id?: number | null;
        };
        RegisterSelf: {
            /** @description Включён ли главный миниапп (`has_main_web_app` из getMe). */
            mini_app?: boolean;
            /** @description Telegram username бота без @ (результат getMe). */
            username: string;
        };
        /**
         * @description Реплики маскотов при получении награды (ключи — маскоты из `anime_mascots`). Каждая необязательна: нет своей у маскота дня — остаётся
         *     общая реплика по редкости. До миграции 0059 ключи были голосами `witty`/`warm`/`dramatic`.
         */
        Replies: {
            aya?: string | null;
            kai?: string | null;
            rei?: string | null;
            yuki?: string | null;
        };
        RewardInfo: {
            /** Format: int64 */
            days: number;
            enabled: boolean;
            plan: string;
        };
        Schedule: {
            /** @description Расписание может быть неполным или устаревшим: есть идущий тайтл, который не проверялся или проверен давно. Экран обязан это сказать. */
            approximate: boolean;
            /** @description Все дни окна по порядку, в том числе пустые. */
            days: components["schemas"]["ScheduleDay"][];
            /** Format: date */
            from: string;
            /** @description Часовой пояс пользователя, по которому нарезаны дни. */
            timezone: string;
            /** Format: date */
            to: string;
        };
        /** @description День окна (в часовом поясе пользователя) с событиями по времени. */
        ScheduleDay: {
            /** Format: date */
            date: string;
            items: components["schemas"]["ScheduleItem"][];
        };
        /** @description Событие расписания: серия тайтла и когда она выходит. */
        ScheduleItem: {
            /** Format: date-time */
            at: string;
            /**
             * Format: double
             * @description Номер серии (бывает дробным: 12.5).
             */
            episode: number;
            /** @description `air_jp` или `dub_ru`. */
            kind: string;
            /** @description `exact` — точное время; `day` — известен только день, часы показывать нельзя. */
            precision: string;
            /**
             * Format: int32
             * @description Просмотрено серий по записи дневника; пусто без записи.
             */
            progress?: number | null;
            status?: components["schemas"]["Status"] | null;
            title: components["schemas"]["TitleBrief"];
        };
        /**
         * @description Вид события расписания, который можно запросить.
         * @enum {string}
         */
        ScheduleKind: "air_jp" | "dub_ru";
        SearchItem: {
            /**
             * Format: int32
             * @description Глав и томов (только манга).
             */
            chapters_total?: number | null;
            /** Format: int32 */
            episodes_aired: number;
            /** Format: int32 */
            episodes_total?: number | null;
            /**
             * Format: int64
             * @description Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней сайт склеивает выдачу и открывает состав.
             *     Заполняется при выдаче, не в запросе поиска.
             */
            franchise_id?: number | null;
            /** Format: int64 */
            id: number;
            in_diary?: components["schemas"]["Status"] | null;
            kind?: string | null;
            /** @description Русское название, а если его нет — оригинальное. */
            name: string;
            name_orig: string;
            /** @description Ссылка на постер; бот обязан уметь показать карточку без картинки. */
            poster_url?: string | null;
            /** @description `anons`, `ongoing`, `released`. */
            release_status: string;
            /** Format: double */
            score?: number | null;
            /** Format: int32 */
            volumes_total?: number | null;
            /** Format: int32 */
            year?: number | null;
        };
        SearchPage: {
            /** @description Результаты пополнены запросом к внешним источникам. */
            from_remote: boolean;
            /** @description Устарело: то же значение, что `from_remote` (поле осталось для совместимости со старыми клиентами). */
            from_shikimori: boolean;
            has_more: boolean;
            items: components["schemas"]["SearchItem"][];
            /**
             * Format: int64
             * @description Смещение следующей страницы.
             */
            next_offset?: number | null;
        };
        /** @enum {string} */
        SearchStatus: "ok" | "empty" | "unavailable" | "rate_limited";
        /** @description Глава внутри сезона манхвы; пролог — нулевая. */
        SeasonPlace: {
            /** Format: double */
            chapter: number;
            /** Format: int32 */
            season: number;
        };
        SecretDetails: {
            condition: string;
            replies?: components["schemas"]["Replies"] | null;
            title: string;
        };
        SendResult: {
            /** @description `false` — такая рекомендация уже ждёт ответа (повтор безопасен, лимит не тратится). */
            created: boolean;
            /** Format: int64 */
            share_id: number;
        };
        SendShare: {
            /**
             * Format: int64
             * @description Тайтл каталога. Хентай и скрытые тайтлы не отправляются (`409 share_unavailable`, без причины).
             */
            title_id: number;
        };
        Settings: {
            /** @description Время ежедневного дайджеста `HH:MM` в часовом поясе пользователя. */
            digest_time: string;
            notifications_enabled: boolean;
            /** @description Тихие часы `HH:MM`; обе границы заданы или обе пусты. */
            quiet_from?: string | null;
            quiet_to?: string | null;
        };
        ShareAcceptResult: {
            /** @description `false` — тайтл уже был в дневнике (запись не изменена). */
            added: boolean;
            /** Format: int64 */
            title_id: number;
        };
        Shelf: {
            /** @description До [`SHELF_LIMIT`] полученных: сначала редкие, при равной редкости свежие. */
            items: components["schemas"]["ShelfItem"][];
            /** @description Маскот дня: его голосом звучат реплики наград. */
            mascot: components["schemas"]["Mascot"];
            /**
             * Format: int64
             * @description Сколько наград есть всего за всё время (закрытые секреты входят в счёт, но не раскрываются).
             */
            total: number;
            /**
             * Format: int64
             * @description Сколько наград получено.
             */
            unlocked: number;
        };
        ShelfItem: {
            /** @description SVG в base64 без префикса (у награды с загруженной иконкой только рамка). */
            artwork: string;
            /** @description Картинка награды с загруженной иконкой: допишите `&size=` (128, 256, 512 или 1024). */
            artwork_url?: string | null;
            code: string;
            /** @description Условие награды из правила: у секретной видно владельцу, а у другого человека только если награда есть и у него самого. */
            condition?: string | null;
            /** Format: int64 */
            goal: number;
            mascot?: components["schemas"]["Mascot"] | null;
            metric?: components["schemas"]["AchievementMetric"] | null;
            rarity: components["schemas"]["AchievementRarity"];
            replies?: components["schemas"]["Replies"] | null;
            secret: boolean;
            /** @description Название награды из правила; у обычных `null`: клиент подписывает их по `code`. */
            title?: string | null;
            /** Format: date-time */
            unlocked_at?: string | null;
        };
        /** @enum {string} */
        ShelfKind: "genre" | "season" | "franchise" | "like";
        /** @description Ссылка на полку. */
        ShelfRef: {
            group?: components["schemas"]["GenreGroup"] | null;
            name: string;
            slug: string;
            /**
             * Format: int64
             * @description Сколько тайтлов каталога под ней.
             */
            titles: number;
        };
        ShelfTitle: {
            /** Format: date */
            aired_on?: string | null;
            /** @description До трёх жанров. */
            genres: string[];
            /** @description Побочная история франшизы: спецвыпуск, пересказ, спин-офф. Вне страницы франшизы всегда `false`. */
            side: boolean;
            status?: components["schemas"]["Status"] | null;
            title: components["schemas"]["TitleBrief"];
        };
        /** @description Все полки раздела. */
        Shelves: {
            /** @description Сезон, который идёт сейчас, и следующий, если премьеры уже известны. */
            fresh: components["schemas"]["ShelfRef"][];
            /** @description Большие первыми. */
            genres: components["schemas"]["ShelfRef"][];
            /** @description Новые первыми; у манги сезонов нет. */
            seasons: components["schemas"]["ShelfRef"][];
            years?: components["schemas"]["YearSpan"] | null;
        };
        SimilarTitles: {
            items: components["schemas"]["TitleBrief"][];
            /** @description Слово адреса страницы «похожие на …» (`/anime/like/{page}`); поля нет — страницы у тайтла нет. */
            page?: string | null;
        };
        /** @description Итог проверки сайта. */
        SiteReview: {
            /** @description `true` — вердикт принят сейчас; `false` — по сайту уже решено (первый вердикт не перезаписывается), в `status` действующее решение. */
            changed: boolean;
            host: string;
            /** Format: int64 */
            id: number;
            sample_url: string;
            /** @description `pending`, `approved` или `rejected`. */
            status: string;
        };
        /**
         * @description Раздел списка — свои файлы карты сайта.
         * @enum {string}
         */
        SitemapSection: "anime" | "manga" | "characters" | "pages";
        /** @enum {string} */
        SlideLayout: "cover" | "text" | "highlight" | "achievements";
        /** @enum {string} */
        Sort: "recent" | "name";
        SourceCard: {
            age_rating?: string | null;
            attribution?: components["schemas"]["Attribution"] | null;
            can_add: boolean;
            /** @description `store_on_add_disabled` или `no_creatable_id`. */
            can_add_reason?: string | null;
            description?: string | null;
            /** @description Название для показа: язык профиля → ромадзи → оригинал → любое. */
            display_name: string;
            dub_subscription_available: boolean;
            /** Format: int32 */
            duration_min?: number | null;
            /** Format: int32 */
            episodes_aired?: number | null;
            /** Format: int32 */
            episodes_total?: number | null;
            external_id: string;
            /** @description Жанры на языке пользователя, если источник их даёт. */
            genres: string[];
            group_key?: string | null;
            /** @description Адрес изображения источника, только если политика разрешает показ. */
            image_url?: string | null;
            in_diary?: components["schemas"]["Status"] | null;
            kind?: string | null;
            manga?: components["schemas"]["MangaBrief"] | null;
            names: components["schemas"]["HitName"][];
            /** @description `anons`, `ongoing`, `released`, у манги ещё `paused` и `discontinued` (если источник сообщил). */
            release_status?: string | null;
            /** Format: double */
            score?: number | null;
            source: string;
            /** @description Официальное название источника (данные, а не оформление). */
            source_name: string;
            /** Format: int64 */
            title_id?: number | null;
            /** @description Страница тайтла у источника (нейтральная ссылка, не на просмотр). */
            url?: string | null;
            /** Format: int32 */
            year?: number | null;
        };
        SourceHit: {
            /** @description Возрастной признак источника как есть (`pg_13`, `R16_PLUS`, ...); 18+ в результатах не бывает. */
            age_rating?: string | null;
            /** @description Можно ли добавить результат в дневник. Известно заранее, чтобы слой отображения не предлагал невозможное. */
            can_add: boolean;
            /** @description Причина отказа при `can_add = false`: `store_on_add_disabled` или `no_creatable_id`. */
            can_add_reason?: string | null;
            /** @description Название для показа: язык профиля → ромадзи → оригинал → любое (выбор сделан на сервере). */
            display_name: string;
            /** @description Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания озвучки допущен и у тайтла он есть. */
            dub_subscription_available: boolean;
            /** Format: int32 */
            episodes_total?: number | null;
            /** @description Идентификатор тайтла у источника. */
            external_id: string;
            /**
             * @description Франшиза, к которой источник относит тайтл (`<источник>:<ключ>`); `null`, если источник франшизы не сообщил.
             *     Тайтлы с одинаковым ключом — одна франшиза.
             */
            group_key?: string | null;
            /** @description Адрес изображения источника, только если политика разрешает показ (`images`). */
            image_url?: string | null;
            in_diary?: components["schemas"]["Status"] | null;
            kind?: string | null;
            manga?: components["schemas"]["MangaBrief"] | null;
            names: components["schemas"]["HitName"][];
            /**
             * @description Побочная история: спешл, ONA/OVA, пересказ, спин-офф, клип или саундтрек вне основной цепочки продолжений. Заполняется только в составе
             *     франшизы (`source-franchise`); в результатах поиска всегда `false`.
             */
            side_story: boolean;
            source: string;
            /**
             * Format: int64
             * @description Тайтл уже есть в каталоге (определено по идентификаторам: своему и перекрёстным), иначе `null`.
             */
            title_id?: number | null;
            /** Format: int32 */
            year?: number | null;
        };
        SourceInfo: {
            attribution?: components["schemas"]["Attribution"] | null;
            capabilities: components["schemas"]["Capabilities"];
            /** @description Код источника для `source` в запросах: `shikimori`, `anilist`, `mal`, `anilibria`. */
            code: string;
            /** @description Отдаётся ли адрес изображения (`false` — слой отображения изображения не получает). */
            images: boolean;
            /** @description Есть ли у источника каталог манги (и включена ли манга). */
            manga: boolean;
            /** @description Официальное название источника (данные, а не оформление). */
            name: string;
            /**
             * Format: int64
             * @description Размер страницы по умолчанию.
             */
            page_size: number;
            /** @description Статус допуска из политики: `confirmed` или `owner_accepted` (остальные не попадают в список). */
            policy: components["schemas"]["PolicyStatus"];
            /** @description Можно ли сохранять тайтл из этого источника при добавлении в дневник. */
            store_on_add: boolean;
        };
        SourceList: {
            /** @description Источник вышедших глав включён: у манги есть уведомления о новых главах. */
            chapters: boolean;
            /** @description Источник по умолчанию: из настроек пользователя, иначе общий (`null`, если список пуст). В него идёт поиск, когда в каталоге пусто. */
            default_source?: string | null;
            /** @description Манга включена: экраны показывают раздел «Манга». */
            manga: boolean;
            /** @description Источники, доступные пользователю для поиска, в порядке приоритета. Пусто — живого поиска нет (остаётся поиск по каталогу). */
            sources: components["schemas"]["SourceInfo"][];
        };
        SourceSearchPage: {
            attribution?: components["schemas"]["Attribution"] | null;
            /** @description Ответ взят из кеша (источник не запрашивался). */
            cached: boolean;
            /** @description Те же результаты, сгруппированные по франшизам (для режима «по франшизам»). */
            franchises: components["schemas"]["FranchiseGroup"][];
            has_more: boolean;
            items: components["schemas"]["SourceHit"][];
            /** Format: int64 */
            page: number;
            /**
             * Format: int64
             * @description Через сколько секунд повторять (`null`, если неизвестно).
             */
            retry_after_secs?: number | null;
            /** @description Стоит ли повторить запрос позже. */
            retryable: boolean;
            /** @description Где искали: код источника или `catalog`. С ним запрашивают следующие страницы. */
            source: string;
            status: components["schemas"]["SearchStatus"];
        };
        SpeechStatus: {
            languages: string[];
            /** Format: int32 */
            max_seconds: number;
            /** Format: int32 */
            requests_per_minute: number;
            /** Format: int32 */
            sample_rate_hz: number;
        };
        /** @description То, что сайт спрашивал при каждом открытии отдельными запросами. Каждая часть совпадает с ответом своей ручки. */
        Start: {
            access?: components["schemas"]["AdminStatus"] | null;
            appearance: components["schemas"]["Appearance"];
            diary_settings: components["schemas"]["DiarySettings"];
            entitlements: components["schemas"]["Entitlements"];
            list_view: components["schemas"]["ListView"];
        };
        StartImport: {
            /** @description Какой список переносить: `anime` (по умолчанию) или `manga` (умеет Shikimori). */
            media?: components["schemas"]["MediaType"];
            /** @description Источник списка: код включённого провайдера, который умеет читать публичные списки (`shikimori`, `anilist`, `mal`, `kitsu`, `yummyanime`). */
            source: string;
            /** @description Ник пользователя на внешнем сервисе (публичный список). */
            username: string;
        };
        Stats: {
            /**
             * Format: double
             * @description Средняя оценка; пусто, если оценок нет.
             */
            avg_rating?: number | null;
            /** @description Динамика по месяцам (от старого к новому, месяцы без событий — нули): с месяца создания аккаунта, не больше последних 12; не зависит от выбранного периода. */
            by_month: components["schemas"]["MonthPoint"][];
            by_status: components["schemas"]["StatusCounts"];
            /**
             * Format: int64
             * @description Просмотрено серий; у манги — прочитано глав.
             */
            episodes: number;
            /**
             * Format: int64
             * @description Примерное время просмотра, минут. Всегда оценка: длительность серии берётся из каталога. У манги всегда ноль: сколько читают главу, источники не знают.
             */
            minutes: number;
            /** @description Всегда `true`: время считается приблизительно. */
            minutes_is_estimate: boolean;
            period: components["schemas"]["Period"];
            /** @description Сколько оценок 1..10: десять чисел, индекс 0 — оценка 1. */
            rating_distribution: number[];
            /** @description Любимые жанры: чаще всего среди начатых тайтлов (без `planned`), не больше пяти. */
            top_genres: components["schemas"]["GenreCount"][];
            /**
             * Format: int64
             * @description Тайтлов в выборке периода.
             */
            total: number;
            /**
             * Format: int64
             * @description Прочитано томов; только у манги, у аниме поля нет.
             */
            volumes?: number | null;
        };
        /**
         * @description Статус записи дневника. В БД — `text` с `CHECK` (не `enum`).
         * @enum {string}
         */
        Status: "planned" | "watching" | "completed" | "on_hold" | "dropped";
        StatusCounts: {
            /** Format: int64 */
            completed: number;
            /** Format: int64 */
            dropped: number;
            /** Format: int64 */
            on_hold: number;
            /** Format: int64 */
            planned: number;
            /** Format: int64 */
            watching: number;
        };
        Story: {
            card: components["schemas"]["StoryCard"];
            slides: components["schemas"]["StorySlide"][];
        };
        StoryCard: {
            in_news: boolean;
            /** Format: date-time */
            published_at?: string | null;
            /** Format: int64 */
            revision: number;
            slug: string;
            status: components["schemas"]["StoryStatus"];
            summary: string;
            title: string;
            /** Format: date-time */
            updated_at: string;
        };
        StoryPage: {
            items: components["schemas"]["StoryCard"][];
            /** Format: int64 */
            next_offset?: number | null;
        };
        StorySlide: {
            /** @description Путь к изображению сайта в /stories/ (png, jpg, webp или avif). */
            image?: string | null;
            layout: components["schemas"]["SlideLayout"];
            /** @description До 800 символов. */
            text?: string | null;
            /** @description Обычный текст без разметки, до 120 символов. */
            title: string;
            /** @description Крупное значение для highlight, например «624». */
            value?: string | null;
        };
        /** @enum {string} */
        StoryStatus: "draft" | "published" | "archived";
        /** @description Дни подряд с отмеченными сериями. */
        Streak: {
            /**
             * Format: int64
             * @description Самая длинная серия за всё время.
             */
            best: number;
            /**
             * Format: int64
             * @description Сколько дней подряд до сегодня включительно; если сегодня серий ещё нет, серия не прерывается и считается до вчера.
             */
            current: number;
        };
        /** @description Подписка на тайтл (в списке). */
        Subscription: {
            /** @description `active`, `finishing` (тайтл завершён, ждём реакцию) — отменённые и закрытые в списке не показываются. */
            state: string;
            /** Format: date-time */
            subscribed_at: string;
            title: components["schemas"]["TitleBrief"];
            /** @description В уведомление добавляется абзац о русской озвучке, если её время известно. */
            with_dub: boolean;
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
        Subscriptions: {
            items: components["schemas"]["Subscription"][];
            /**
             * Format: int64
             * @description Предел активных подписок по тарифу; пусто — без предела.
             */
            limit?: number | null;
            /** Format: int64 */
            remaining?: number | null;
            /** Format: int64 */
            used: number;
        };
        SuccessfulPaymentRequest: {
            currency: string;
            invoice_payload: string;
            is_first_recurring?: boolean | null;
            is_recurring?: boolean | null;
            provider_payment_charge_id?: string | null;
            /**
             * Format: int64
             * @description unix-время конца оплаченного периода (только у рекуррентных платежей).
             */
            subscription_expiration_date?: number | null;
            telegram_payment_charge_id: string;
            /** Format: int64 */
            total_amount: number;
        };
        Summary: {
            counts: components["schemas"]["StatusCounts"];
            /**
             * @description Те же счётчики в строках списка, сгруппированного по франшизам (`GET /me/diary/groups`): франшиза с несколькими записями — одна строка,
             *     она считается в каждом статусе, в котором у неё есть запись.
             */
            grouped: components["schemas"]["StatusCounts"];
            /**
             * Format: int64
             * @description Строк в списке по франшизам на вкладке «Все».
             */
            grouped_total: number;
            /**
             * Format: int64
             * @description Лимит записей на тарифе; пусто = безлимит.
             */
            limit?: number | null;
            /** Format: int64 */
            remaining?: number | null;
            /**
             * Format: int64
             * @description Видимых записей всего.
             */
            total: number;
            /**
             * Format: int64
             * @description Сколько записей занято по счётчику лимита.
             */
            used: number;
        };
        /** @description Сообщение команды: в каком топике оно написано и на что отвечает. */
        SupportAnswer: {
            /** Format: int64 */
            reply_to?: number | null;
            /** Format: int64 */
            topic_id?: number | null;
        };
        /** @description Что показать команде в карточке нового топика. */
        SupportPerson: {
            /**
             * Format: int64
             * @description Сколько записей в дневнике: аниме и манга.
             */
            anime: number;
            /** Format: int64 */
            manga: number;
            plan_name: string;
            /** Format: date-time */
            since: string;
        };
        SupportPost: {
            /**
             * Format: int64
             * @description Копия в топике.
             */
            message_id: number;
            /**
             * Format: int64
             * @description Сообщение человека в личке с ботом.
             */
            user_message_id: number;
        };
        /** @description Кому передать ответ команды. */
        SupportRecipient: {
            language: string;
            /** Format: int64 */
            telegram_id: number;
            /**
             * Format: int64
             * @description Сообщение человека, на которое отвечают; пусто — ответ не на конкретное сообщение.
             */
            user_message_id?: number | null;
        };
        /** @enum {string} */
        SupportState: "started" | "continued" | "spam";
        /** @enum {string} */
        SupportStatus: "open" | "closed" | "spam";
        SupportThread: {
            person: components["schemas"]["SupportPerson"];
            state: components["schemas"]["SupportState"];
            /**
             * Format: int64
             * @description Топик человека; пусто — его ещё нет, бот создаёт его и сообщает номер.
             */
            topic_id?: number | null;
        };
        /**
         * @description Пометка карточки.
         * @enum {string}
         */
        Tag: "fresh" | "in_plans" | "sequel" | "prequel" | "side_story";
        /** @description Тег на карточке: ключ, название, уровень (у тегов-уровней). */
        TagBadge: {
            key: string;
            /** Format: int32 */
            level?: number | null;
            ru: string;
        };
        /** @description Тег каталога для фильтра: ключ, название, вид и сколько видимых тайтлов его имеют. */
        TagOption: {
            /** Format: int64 */
            count: number;
            key: string;
            /** @description `flag` или `level`. */
            kind: string;
            ru: string;
        };
        TasteExport: {
            catalog: components["schemas"]["ExportFeature"][];
            entries: components["schemas"]["ExportEntry"][];
            /** @description Названия жанров из признаков. */
            genres: components["schemas"]["ExportGenre"][];
            /** @description Шкала оценок относительная (оценок достаточно, чтобы читать их по вашему распределению). */
            relative_scale: boolean;
            /** Format: int64 */
            visible_titles: number;
            vocab_version: string;
        };
        /**
         * @description Насколько можно верить оценкам похожих тайтлов: каждая франшиза дневника с оценкой угадывается по остальным франшизам (не по своим сезонам), число — корреляция
         *     предсказания с настоящей оценкой (−1…1; около нуля — не лучше случайного). Пока она не заметно выше нуля, оценки на порядок не влияют вовсе.
         */
        TasteFit: {
            /**
             * Format: int64
             * @description Сколько франшиз с оценкой участвует в проверке.
             */
            rated_franchises: number;
            /**
             * Format: double
             * @description Какая доля влияния оценок включена, 0…1 (0 — порядок строится только по сходству с тем, что вы смотрите).
             */
            trust: number;
            /**
             * Format: double
             * @description Корреляция проверки по франшизам; `null` — франшиз с оценкой мало.
             */
            validation?: number | null;
        };
        TasteGenre: {
            /**
             * Format: int64
             * @description В скольких франшизах вашей истории встречается жанр.
             */
            count: number;
            name: string;
        };
        TasteSummary: {
            fit: components["schemas"]["TasteFit"];
            /**
             * Format: int64
             * @description Сколько разных франшиз в вашей истории: сезоны одной франшизы вкус считают один раз.
             */
            franchises: number;
            /**
             * Format: int64
             * @description Сколько из них с оценкой.
             */
            rated_titles: number;
            /**
             * Format: int64
             * @description Сколько ваших тайтлов дали сигнал вкусу (без «в планах»).
             */
            signal_titles: number;
            /** @description Жанры, которые в вашей истории встречаются заметно чаще, чем в каталоге. */
            typical_genres: components["schemas"]["TasteGenre"][];
            /** @description Теги, которые в вашей истории встречаются заметно чаще, чем в каталоге. */
            typical_tags: components["schemas"]["TasteTag"][];
        };
        /** @description Тег вкуса; у тегов-уровней `bucket` — `low` (0–1) или `high` (2–3). */
        TasteTag: {
            bucket?: string | null;
            /**
             * Format: int64
             * @description В скольких франшизах вашей истории встречается тег.
             */
            count: number;
            key: string;
            ru: string;
        };
        /**
         * @description Значение поля входа, как его присылает Telegram: строка (`first_name`, `hash`) или целое число (`id`, `auth_date`).
         *     Только для описания контракта: тело разбирается как JSON и проверяется в [`login_fields`].
         */
        TelegramFieldValue: string | number;
        /** @description Поля, которые Telegram вернул во фрагменте `#tgAuthResult`, и метка начатого входа. */
        TelegramLoginBody: {
            /** @description Поля как есть (`id`, `first_name`, `username`, `photo_url`, `auth_date`, `hash`): подпись покрывает все присланные. */
            fields: {
                [key: string]: components["schemas"]["TelegramFieldValue"];
            };
            /** @description Язык страницы, с которой входят: достаётся новому аккаунту. У того, кто уже есть, язык не меняется. */
            language?: components["schemas"]["Lang"];
            /** @description Метка из `/v1/auth/telegram/config`: должна совпасть с cookie `__Host-login`. */
            state: string;
        };
        /** @description Что нужно странице входа, чтобы отправить человека в Telegram. */
        TelegramLoginConfig: {
            /** @description Числовой id бота хаба (часть токена до `:`): параметр `bot_id` адреса `oauth.telegram.org/auth`. */
            bot_id: string;
            /** @description Метка начатого входа; такая же лежит в cookie `__Host-login`. Страница присылает её обратно с полями Telegram. */
            state: string;
        };
        TelegramName: {
            /** @description Имя и фамилия из Telegram. */
            name: string;
            /** Format: int64 */
            telegram_id: number;
        };
        TestEventAccepted: {
            /** @description id записи в Redis Stream. */
            id: string;
        };
        TestEventRequest: {
            /** @description Имя бота-получателя (`announcer`, `subs`, ...) или `*` для всех. */
            target: string;
        };
        /** @description Ответы о тайтле на языке страницы; сказать нечего — список пуст. */
        TitleAnswers: {
            items: components["schemas"]["Answer"][];
        };
        /** @description Тайтл рядом с записью: достаточно, чтобы нарисовать строку списка и карточку. */
        TitleBrief: {
            /** Format: int32 */
            episodes_aired: number;
            /** Format: int32 */
            episodes_total?: number | null;
            /**
             * Format: int64
             * @description Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы (заполняется при выдаче).
             */
            franchise_id?: number | null;
            /** Format: int64 */
            id: number;
            kind?: string | null;
            manga?: components["schemas"]["MangaBrief"] | null;
            name: string;
            name_orig: string;
            poster_url?: string | null;
            /** @description `anons`, `ongoing`, `released`; у манги ещё `paused` и `discontinued`. */
            release_status: string;
            /** Format: double */
            score?: number | null;
            /** @description Часть адреса страницы тайтла после id (`/anime/{id}-{slug}`); пустая — адрес только из id. */
            slug: string;
            /** @description Допущенные источники, давшие данные тайтла (заполняется при выдаче). */
            sources: components["schemas"]["TitleSource"][];
            /** Format: int32 */
            year?: number | null;
        };
        TitleCard: {
            /** @description Пользователь уже подписан на озвучку этого тайтла. */
            dub_subscribed: boolean;
            /** @description Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания допущен и он знает этот тайтл. */
            dub_subscription_available: boolean;
            entry?: components["schemas"]["EntryData"] | null;
            invite?: components["schemas"]["MangaInvite"] | null;
            levels: components["schemas"]["TagBadge"][];
            opinion?: components["schemas"]["MascotOpinion"] | null;
            /** @description Наша разметка тегов (R10): флаги и уровни 0–3 в порядке словаря; пусто — тайтл не размечен (клиент тогда не показывает блок). */
            tags: components["schemas"]["TagBadge"][];
            title: components["schemas"]["TitleDetails"];
        };
        TitleCharacters: {
            /** @description Главные герои в порядке источника. */
            items: components["schemas"]["CharacterBrief"][];
        };
        TitleDetails: {
            /** @description Аниме: манга, манхва и ранобэ, по которым оно снято, и до какой главы дошло. Поля нет — не знаем или раздел «Манга» выключен. */
            adapted_from?: components["schemas"]["AnimeSource"][];
            /** @description Возрастной рейтинг Shikimori (`g`, `pg`, `pg_13`, `r`, `r_plus`; `rx` сюда не попадает). */
            age_rating?: string | null;
            /** Format: date */
            aired_on?: string | null;
            /**
             * @description Источник данных, выбранный для этого тайтла: его собственный выбор, иначе общий из настроек; `null` — общий приоритет каталога
             *     (заполняется при выдаче карточки пользователю).
             */
            chosen_source?: string | null;
            description?: string | null;
            /** @description Чей текст описания («MAL Rewrite»), если источник его назвал: показываем подписью. */
            description_credit?: string | null;
            /**
             * Format: int32
             * @description Длительность серии, минут.
             */
            duration_min?: number | null;
            /** Format: int32 */
            episodes_aired: number;
            /** Format: int32 */
            episodes_total?: number | null;
            /**
             * Format: int64
             * @description Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы.
             */
            franchise_id?: number | null;
            genres: string[];
            /** Format: int64 */
            id: number;
            kind?: string | null;
            latest_chapter?: components["schemas"]["LatestChapter"] | null;
            /** @description Ссылки на страницы тайтла у источников в порядке предпочтения (`CATALOG_LINK_PRIORITY`, исключения `CATALOG_LINK_EXCLUDE`). */
            links: components["schemas"]["TitleLink"][];
            manga?: components["schemas"]["MangaBrief"] | null;
            name: string;
            name_orig: string;
            /**
             * Format: date-time
             * @description Когда выйдет следующая серия (только у идущих).
             */
            next_episode_at?: string | null;
            /** @description Как ещё называют тайтл: другие переводы, английское и японское названия. Поля нет — других не знаем. */
            other_names?: string[];
            poster_url?: string | null;
            release_status: string;
            /** Format: double */
            score?: number | null;
            season?: components["schemas"]["TitleSeason"] | null;
            /** @description Часть адреса страницы тайтла после id (`/anime/{id}-{slug}`); пустая — адрес только из id. */
            slug: string;
            /** @description Допущенные источники, давшие данные тайтла (в порядке приоритета). */
            sources: components["schemas"]["TitleSource"][];
            /** @description Расписание выходов вперёд: ближайшая серия точная (дата Shikimori), следующие — прогноз по неделе (`estimated`). Пусто, если даты нет. */
            upcoming: components["schemas"]["UpcomingEpisode"][];
            /** @description Предпочтительная ссылка для сообщений пользователю; `null`, если ссылок нет или все источники исключены. */
            url?: string | null;
            /** Format: int32 */
            year?: number | null;
        };
        /** @description Друг, у которого есть тайтл: что он разрешил видеть и что у него в дневнике. */
        TitleFriend: {
            /** @description Что друг разрешил вам смотреть (здесь всегда `list` или выше: закрытые друзья не показываются). */
            access: components["schemas"]["Level"];
            /** Format: int64 */
            link_id: number;
            /** @description Как человек называется у друзей: его alias, иначе имя из хаба. */
            name: string;
            /**
             * Format: int32
             * @description Серия, у манги — глава.
             */
            progress: number;
            /**
             * Format: int32
             * @description Прочитано томов; только у манги.
             */
            progress_volumes?: number | null;
            /**
             * Format: int32
             * @description Оценка друга: только с уровня `ratings`; иначе поля нет в ответе.
             */
            rating?: number | null;
            status: components["schemas"]["Status"];
        };
        TitleFriends: {
            items: components["schemas"]["TitleFriend"][];
        };
        /** @description Ссылка на тайтл у источника. */
        TitleLink: {
            provider: string;
            url: string;
        };
        /** @description Состояние уведомлений по тайтлу: что показать в подменю тайтла. */
        TitleNotify: {
            /** @description Подписаться можно: тайтл виден и не завершён. */
            available: boolean;
            /** @description Абзац об озвучке можно включить: функция включена и AniLiberty знает тайтл. */
            dub_available: boolean;
            /** @description Подписка на сам выход русской озвучки (отдельная, по факту выхода серии). */
            dub_subscribed: boolean;
            settings: components["schemas"]["NotifySettings"];
            subscribed: boolean;
            /** Format: int64 */
            title_id: number;
            /** @description Почему нельзя: `finished` (тайтл завершён), `no_chapters` (манга: официальных глав на английском не знаем, уведомлять было бы не о чем) или `not_found`. */
            unavailable_reason?: string | null;
            with_dub: boolean;
        };
        /** @description Сезон премьеры в карточке: слово адреса `/anime/season/{slug}` и название. */
        TitleSeason: {
            name: string;
            slug: string;
        };
        /** @description Источник, давший данные тайтла. */
        TitleSource: {
            code: string;
            /** @description Официальное название источника. */
            name: string;
        };
        TitleSourceResult: {
            franchise?: components["schemas"]["FranchiseOffer"] | null;
            /**
             * @description У тайтла есть данные выбранного источника: они были или подтянуты сейчас (поиск тайтла у источника по названию и перекрёстным id).
             *     `false` — выбор сохранён, но данных пока нет (источник не знает тайтл или недоступен): показаны общие.
             */
            has_data: boolean;
            /** @description Выбранный для тайтла источник; `null` — выбор сброшен. */
            source?: string | null;
            /** Format: int64 */
            title_id: number;
        };
        /** @description Ссылка записи вместе с тайтлом: так карточки списка получают все ссылки одним запросом, а не по запросу на карточку. */
        TitleWatchLink: {
            host: string;
            status: string;
            /** Format: int64 */
            title_id: number;
            url: string;
        };
        Transcript: {
            /** @description Черновик. Пустая строка, если распознать речь не удалось. */
            text: string;
        };
        UnnamedFriend: {
            /**
             * Format: int64
             * @description Telegram-идентификатор друга, чтобы бот спросил его имя у Telegram. Пользователю не показывается.
             */
            telegram_id: number;
        };
        UnnamedFriends: {
            items: components["schemas"]["UnnamedFriend"][];
        };
        /** @description Серия, которая ещё не вышла. */
        UpcomingEpisode: {
            /**
             * Format: date-time
             * @description Когда выйдет (UTC). Для ближайшей серии — дата источника, для остальных — прогноз.
             */
            at: string;
            /**
             * Format: int32
             * @description Номер серии.
             */
            episode: number;
            /** @description `true` — прогноз по еженедельному выходу, `false` — дата от источника. */
            estimated: boolean;
        };
        UsageRequest: {
            /**
             * Format: int64
             * @description Сколько единиц потребить (по умолчанию 1, от 1 до 1000).
             */
            amount?: number | null;
        };
        UsageResult: {
            key: string;
            /** Format: int64 */
            limit?: number | null;
            period: string;
            /** Format: date */
            period_start: string;
            /** Format: int64 */
            remaining?: number | null;
            /** Format: int64 */
            used: number;
        };
        /** @enum {string} */
        Verdict: "approve" | "reject";
        VisitBody: {
            /** @description Сайт открыт миниаппом Telegram: в отчётах вместо браузера стоит Telegram. */
            app?: boolean;
            events: components["schemas"]["VisitEvent"][];
            /** @description Метка из ссылки (`?from=`). */
            from?: string | null;
            /** @description Откуда пришли (`document.referrer`); сохраняется только имя сайта. */
            referrer?: string | null;
        };
        /** @description Считаем ли посещения этого браузера. */
        VisitChoice: {
            counted: boolean;
            /**
             * Format: int32
             * @description Сколько дней хранятся подробности.
             */
            keep_days: number;
            /** @description Куда написать о данных и по любым вопросам: бот хаба, сразу на вводе вопроса. Пусто — поддержка не настроена. */
            support_url?: string | null;
        };
        VisitChoiceBody: {
            counted: boolean;
        };
        /** @description Что случилось на странице. */
        VisitEvent: {
            /** @enum {string} */
            kind: "view";
            path: string;
        } | {
            /** @enum {string} */
            kind: "time";
            path: string;
            /** Format: int32 */
            seconds: number;
        };
        /** @description Сэйю рядом с героем. */
        VoiceBrief: {
            /** Format: int64 */
            id: number;
            name: string;
        };
        /** @description Роль сэйю в другом аниме каталога. */
        VoiceRole: {
            /** Format: int64 */
            character_id: number;
            image_url?: string | null;
            name: string;
            /** @description Самый популярный тайтл с этим персонажем. */
            title: components["schemas"]["TitleBrief"];
        };
        /** @description Ссылка записи дневника и вердикт по её сайту. */
        WatchLink: {
            host: string;
            /** @description `pending` — сайт ещё не проверен, `approved` — одобрен. Ссылки отклонённых сайтов не хранятся (см. [`decide`]). */
            status: string;
            /** Format: date-time */
            updated_at: string;
            url: string;
        };
        WatchLinks: {
            items: components["schemas"]["TitleWatchLink"][];
            /** @description Только iframe провайдера для доступных владельцу записей. Ссылки пользователя сюда не попадают. */
            players?: components["schemas"]["DiaryPlayer"][];
        };
        /** @description Крайние годы выхода тайтлов раздела: границы выбора периода. */
        YearSpan: {
            /** Format: int32 */
            from: number;
            /** Format: int32 */
            to: number;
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
    health: {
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
                    "application/json": components["schemas"]["Health"];
                };
            };
        };
    };
    ready: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Готов */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Ready"];
                };
            };
            /** @description Зависимость недоступна */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Ready"];
                };
            };
        };
    };
    art: {
        parameters: {
            query?: {
                /** @description Разрешение иконки: 128, 256 (по умолчанию), 512 или 1024; отдаётся ближайший сохранённый уровень не меньше запрошенного. */
                size?: number;
            };
            header?: never;
            path: {
                icon_id: string;
                /** @description common, uncommon, rare, epic, legendary, mythic */
                rarity: string;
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
                    "image/svg+xml": string;
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_passkey_login_options: {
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
                    "application/json": components["schemas"]["PasskeyOptions"];
                };
            };
            /** @description Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или не https */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Не вошёл, не администратор или вход в админку не настроен */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description У администратора нет ни одного passkey */
            409: {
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
        };
    };
    admin_passkey_login_verify: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasskeyLoginBody"];
            };
        };
        responses: {
            /** @description Админская сессия открыта: cookie `__Host-admin` */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Ключ не прошёл проверку; `code = login_rejected`, `extra.reason = passkey` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или не https */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Не вошёл, не администратор или вход в админку не настроен */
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
        };
    };
    admin_session: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Админская сессия открыта: cookie `__Host-admin` */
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
            /** @description Не вошёл, не администратор или вход в админку не настроен */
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
        };
    };
    admin_status: {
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
                    "application/json": components["schemas"]["AdminStatus"];
                };
            };
            /** @description Не вошёл, не администратор или вход в админку не настроен */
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
    logout: {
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
    logout_all: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Все сессии пользователя отозваны */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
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
    merge_preview: {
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
                    "application/json": components["schemas"]["MergePreview"];
                };
            };
            /** @description Нет сессии либо `login_rejected`: `state` (предложение устарело), `taken`, `another`, `disabled` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    merge_accounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Аккаунты слиты */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нет сессии либо `login_rejected`: `state` (предложение устарело), `busy` (в исчезающем аккаунте идёт импорт), `taken`, `another`, `disabled` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    oauth_finish: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OauthFinishBody"];
            };
        };
        responses: {
            /** @description Готово. При входе — cookie `__Host-session` */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Отказ; `code = login_rejected`, причина в `extra.reason` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    oauth_start: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Сервис входа */
                provider: components["schemas"]["Provider"];
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OauthStartBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OauthStart"];
                };
            };
            /** @description Привязка без входа на сайт */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или аккаунт заблокирован */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Вход через этот сервис не настроен */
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
        };
    };
    login_providers: {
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
                    "application/json": components["schemas"]["LoginProviders"];
                };
            };
        };
    };
    login_config: {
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
                    "application/json": components["schemas"]["TelegramLoginConfig"];
                };
            };
            /** @description Вход с сайта не настроен (нет токена бота хаба) */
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
        };
    };
    telegram_link: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TelegramLoginBody"];
            };
        };
        responses: {
            /** @description Telegram привязан, сессия этого браузера обновлена */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Отказ; `code = login_rejected`, причина в `extra.reason` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    login: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TelegramLoginBody"];
            };
        };
        responses: {
            /** @description Вход выполнен: cookie `__Host-session`, метка входа стёрта */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Вход отклонён; `code = login_rejected`, причина в `extra.reason` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    miniapp: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MiniAppLoginBody"];
            };
        };
        responses: {
            /** @description Вошли: cookie `__Host-session`, если сессии этого человека ещё не было */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Вход отклонён; `code = login_rejected`, причина в `extra.reason` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    list_bots: {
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
                    "application/json": components["schemas"]["BotInfo"][];
                };
            };
            401: {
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
    register_self: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RegisterSelf"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BotInfo"];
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
            401: {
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
            /** @description Бота нет в реестре */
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
    search_catalog: {
        parameters: {
            query: {
                /** @description Строка поиска, 2..100 символов. Регистр и `ё/е` не важны, опечатки терпимы. */
                q: string;
                /** @description Размер страницы, 1..20 (по умолчанию 8). */
                limit?: number;
                /** @description Смещение, 0..1000. */
                offset?: number;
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
                    "application/json": components["schemas"]["SearchPage"];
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
            401: {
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
        };
    };
    get_catalog_selection: {
        parameters: {
            query?: {
                media?: components["schemas"]["MediaType"];
                /** @description Слова жанров через запятую (`fantasy,romance`), до шести; тайтл подходит, если есть все. */
                genres?: string;
                /** @description Период выхода: два месяца включительно, `2020-01..2022-12`. Целые кварталы считаются сезонами. */
                period?: string;
                /** @description С какого места продолжить список. */
                offset?: number;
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
                    "application/json": components["schemas"]["CatalogShelf"];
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
            401: {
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_source_franchise: {
        parameters: {
            query: {
                /** @description Код источника из `GET /v1/catalog/sources`; франшизы отдают не все (сейчас Shikimori). */
                source: string;
                /** @description Идентификатор любого тайтла франшизы у источника. */
                external_id: string;
                /** @description Страница с 1 (по умолчанию 1, не больше 10). */
                page?: number;
                /** @description Размер страницы, 1..20 (по умолчанию 8). */
                limit?: number;
                /**
                 * @description Только основная история (ТВ-сериалы и фильмы цепочки продолжений, без побочных историй, спешлов, пересказов, клипов); по умолчанию — как в
                 *     настройке пользователя `main_story_only`.
                 */
                main_only?: boolean;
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
                    "application/json": components["schemas"]["FranchisePage"];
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
            401: {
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
    search_source: {
        parameters: {
            query: {
                /**
                 * @description Код источника из `GET /v1/catalog/sources` или `catalog` — свой каталог. Не указан — решает API: каталог, а если в нём пусто, источник
                 *     из настроек пользователя (не выбран — общий); следующие страницы просят с `source` из ответа. `all` зарезервирован и пока отвечает 400.
                 */
                source?: string;
                /** @description Строка поиска, 2..100 символов; русский, английский, ромадзи, японский. */
                q: string;
                /** @description Страница с 1 (по умолчанию 1, не больше 10). */
                page?: number;
                /** @description Размер страницы, 1..20 (по умолчанию 8). */
                limit?: number;
                /**
                 * @description Режим «по франшизам»: у источников, которые не называют франшизу в результатах (AniLiberty, Annict…), строки одной франшизы склеиваются
                 *     (для этого узнаётся состав, до 4 запросов на страницу; результат кешируется). По умолчанию выключено.
                 */
                group?: boolean;
                /** @description Раздел: `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). Пока манга выключена, отвечает 404. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["SourceSearchPage"];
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
            401: {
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
    get_source_title: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
            };
            header?: never;
            path: {
                /** @description код источника из `GET /v1/catalog/sources` */
                source: string;
                /** @description идентификатор тайтла у источника */
                external_id: string;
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
                    "application/json": components["schemas"]["SourceCard"];
                };
            };
            401: {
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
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
    list_search_sources: {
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
                    "application/json": components["schemas"]["SourceList"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_title: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["TitleCard"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Нет такого тайтла (или он скрыт, или 18+) */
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
    get_title_similar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["SimilarTitles"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    digest_exchange: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DigestReply"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    editorial_exchange: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialReply"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    editorial_topic: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialTopicRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialAccepted"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    editorial_votes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialVotes"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialAccepted"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    channel_sync: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ChannelSync"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ChannelWork"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    test_event: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TestEventRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TestEventAccepted"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_me: {
        parameters: {
            query?: {
                /** @description Добавить в ответ всё, что нужно первому экрану сайта (`start`): один запрос вместо шести. */
                start?: boolean;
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
                    "application/json": components["schemas"]["Profile"];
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
            401: {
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
    patch_me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PatchProfile"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Profile"];
                };
            };
            /** @description Неизвестный часовой пояс, язык и т.п. (код invalid_payload) */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            401: {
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
    my_achievements: {
        parameters: {
            query?: {
                /** @description Календарный год с 1900 по текущий. Без параметра — за всё время. */
                year?: number;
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
                    "application/json": components["schemas"]["Achievements"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    bot_state: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BotStateRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BotState"];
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
            401: {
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
    diary_activity: {
        parameters: {
            query?: {
                /** @description Сколько недель показать (1..53), по умолчанию 18. Окно кончается сегодняшним днём пользователя и начинается с понедельника. */
                weeks?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["Activity"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    diary_commands: {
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
                    "application/json": components["schemas"]["CommandAccess"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Команды недоступны */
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
    preview_diary_command: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PreviewCommand"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CommandPreview"];
                };
            };
            /** @description Неверная схема, язык или выбор, которого вопрос не предлагал */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Команды недоступны */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Тело больше 32 КиБ */
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Больше 30 запросов в минуту */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Источник выбранного тайтла недоступен */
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
    list_dub_subscriptions: {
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
                    "application/json": components["schemas"]["DubSubscriptions"];
                };
            };
            /** @description Функция выключена */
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
    subscribe_dub: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Подписка уже была */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DubSubscribeResult"];
                };
            };
            /** @description Подписка создана */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DubSubscribeResult"];
                };
            };
            /** @description Функция выключена, тайтла нет, он скрыт или 18+ */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description У тайтла нет русской озвучки (dub_unavailable) */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Лимит подписок тарифа (limit_exceeded) */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    unsubscribe_dub: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Подписки больше нет */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Функция выключена */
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
    list_diary_entries: {
        parameters: {
            query?: {
                /** @description Фильтр по статусу. */
                status?: components["schemas"]["Status"];
                /** @description `recent` (по умолчанию) или `name`. */
                sort?: components["schemas"]["Sort"];
                /** @description Фильтр по жанру каталога (`id` из `GET /v1/me/diary/facets`); отсутствует — все жанры. */
                genre_id?: number;
                /** @description Фильтр по своей оценке записи, 1..10; отсутствует — любые. */
                rating?: number;
                /** @description Только отслеживаемые тайтлы (есть подписка на выход серий или озвучки); отсутствует или `false` — все. */
                tracked?: boolean;
                /** @description Курсор из `next_cursor` предыдущей страницы. */
                cursor?: string;
                /** @description Размер страницы, 1..50 (по умолчанию 8). */
                limit?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["EntryPage"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    create_diary_entry: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateEntry"];
            };
        };
        responses: {
            /** @description Запись уже была */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CreateResult"];
                };
            };
            /** @description Запись создана */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CreateResult"];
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
            /** @description Тайтла нет, он скрыт или 18+ */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Лимит записей тарифа (limit_exceeded) */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    create_diary_entry_from_source: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddFromSource"];
            };
        };
        responses: {
            /** @description Запись уже была */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CreateResult"];
                };
            };
            /** @description Запись создана */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CreateResult"];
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
            /** @description Источник не допущен, тайтла нет у источника, он скрыт или 18+ */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Добавить нельзя: источник не разрешает хранить тайтл или не создаёт тайтлы без перекрёстного идентификатора */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Лимит записей тарифа (limit_exceeded) или квота запросов к источникам (rate_limited) */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Источник недоступен, запрос можно повторить позже */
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
    get_diary_entry: {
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
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Entry"];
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
    delete_diary_entry: {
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
            /** @description Удалено */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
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
    patch_diary_entry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PatchEntry"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Entry"];
                };
            };
            /** @description Нарушено правило записи (потолок прогресса, оценка, заметка) */
            400: {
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
            /** @description Запись изменилась после `expected_updated_at` */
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
    mark_known_read: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id манги */
                title_id: number;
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
                    "application/json": components["schemas"]["Entry"];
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
    get_watch_link: {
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
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WatchLink"];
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
    put_watch_link: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutWatchLink"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WatchLink"];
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
    delete_watch_link: {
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
            /** @description Ссылки больше нет */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_entry_neighbors: {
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
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EntryNeighbors"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_diary_facets: {
        parameters: {
            query?: {
                /** @description Считать только записи этого статуса; отсутствует — все. */
                status?: components["schemas"]["Status"];
                /** @description Выбранный жанр: он всегда есть в ответе, даже если у него 0 записей. */
                genre_id?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["DiaryFacets"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    list_diary_franchises: {
        parameters: {
            query?: {
                /** @description Считать записи этого статуса (вкладка списка); отсутствует — все. */
                status?: components["schemas"]["Status"];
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
                    "application/json": components["schemas"]["FranchiseChips"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    add_diary_franchise_from_source: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddFromSourceFranchise"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AddAllResult"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Источник не допущен или не отдаёт франшизы */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Квота запросов к источникам */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Источник недоступен */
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
    get_diary_franchise: {
        parameters: {
            query?: {
                /**
                 * @description Только основная история: побочные тайтлы каталога, которых нет в дневнике, скрываются; по умолчанию — как в настройке пользователя `main_story_only`.
                 *     Основная история определяется по составу у источника; не удалось — показывается весь состав (`main_only = false` в ответе).
                 */
                main_only?: boolean;
            };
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
                    "application/json": components["schemas"]["FranchiseView"];
                };
            };
            401: {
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
    add_diary_franchise: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор франшизы каталога */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddAll"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AddAllResult"];
                };
            };
            401: {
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
            /** @description Квота запросов к источникам */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Источник недоступен */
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
    put_franchise_source: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор франшизы каталога */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutTitleSource"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FranchiseSourceResult"];
                };
            };
            401: {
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
    list_diary_groups: {
        parameters: {
            query?: {
                /** @description Фильтр по статусу. */
                status?: components["schemas"]["Status"];
                /** @description `recent` (по умолчанию) или `name`. */
                sort?: components["schemas"]["Sort"];
                /** @description Фильтр по жанру каталога (`id` из `GET /v1/me/diary/facets`); отсутствует — все жанры. */
                genre_id?: number;
                /** @description Фильтр по своей оценке записи, 1..10; отсутствует — любые. */
                rating?: number;
                /** @description Только отслеживаемые тайтлы (есть подписка на выход серий или озвучки); отсутствует или `false` — все. */
                tracked?: boolean;
                /** @description Курсор из `next_cursor` предыдущей страницы. */
                cursor?: string;
                /** @description Размер страницы, 1..50 (по умолчанию 8). */
                limit?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["GroupedPage"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    start_diary_import: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StartImport"];
            };
        };
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ImportJob"];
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
            /** @description Импорт недоступен на тарифе (feature_disabled) */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Уже есть активная задача */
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
    active_diary_import: {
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
                    "application/json": components["schemas"]["ActiveImport"];
                };
            };
        };
    };
    start_diary_import_file: {
        parameters: {
            query?: {
                /** @description Имя файла для показа в отчёте (необязательно). */
                name?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/octet-stream": number[];
            };
        };
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ImportJob"];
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
            /** @description Импорт недоступен на тарифе (feature_disabled) */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Уже есть активная задача */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Файл больше предела тела запроса */
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_diary_import: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id задачи */
                id: string;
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
                    "application/json": components["schemas"]["ImportJob"];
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
    list_watch_links: {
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
                    "application/json": components["schemas"]["WatchLinks"];
                };
            };
        };
    };
    get_diary_list_view: {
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
                    "application/json": components["schemas"]["ListView"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    put_diary_list_view: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ListView"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ListView"];
                };
            };
            /** @description Неизвестный жанр */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    answer_manga_invite: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id досмотренного аниме */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AnswerInvite"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InviteAnswered"];
                };
            };
            /** @description У аниме нет известного продолжения в манге */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description limit_exceeded: лимит записей манги */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_diary_settings: {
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
                    "application/json": components["schemas"]["DiarySettings"];
                };
            };
        };
    };
    put_diary_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutDiarySettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DiarySettings"];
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
        };
    };
    diary_stats: {
        parameters: {
            query?: {
                /** @description `all` (по умолчанию) или `year`. */
                period?: components["schemas"]["Period"];
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["Stats"];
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
        };
    };
    diary_summary: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["Summary"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    put_title_source: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор тайтла каталога */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutTitleSource"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TitleSourceResult"];
                };
            };
            401: {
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
    get_entitlements: {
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
                    "application/json": components["schemas"]["Entitlements"];
                };
            };
            401: {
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
    get_feature: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Ключ фичи `<бот>.<фича>` */
                key: string;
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
                    "application/json": components["schemas"]["FeatureState"];
                };
            };
            401: {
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
    list_friends: {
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
                    "application/json": components["schemas"]["FriendList"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    list_friend_blocks: {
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
                    "application/json": components["schemas"]["BlockItem"][];
                };
            };
        };
    };
    unblock_friend: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор блокировки */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Снята */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_title_friends: {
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
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TitleFriends"];
                };
            };
        };
    };
    get_friends_feed: {
        parameters: {
            query?: {
                cursor?: string;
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
                    "application/json": components["schemas"]["FriendsFeed"];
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
        };
    };
    list_friend_invites: {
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
                    "application/json": components["schemas"]["InviteItem"][];
                };
            };
        };
    };
    create_friend_invite: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateInvite"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InviteCreated"];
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
        };
    };
    accept_friend_invite: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CodeBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AcceptResult"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    preview_friend_invite: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CodeBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvitePreview"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    revoke_friend_invite: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор приглашения */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Отозвано */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    put_friend_names: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutNames"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NamesSaved"];
                };
            };
        };
    };
    get_friends_now: {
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
                    "application/json": components["schemas"]["FriendsNow"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_friend_settings: {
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
                    "application/json": components["schemas"]["FriendSettings"];
                };
            };
        };
    };
    put_friend_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutFriendSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FriendSettings"];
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
        };
    };
    list_incoming_shares: {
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
                    "application/json": components["schemas"]["IncomingShare"][];
                };
            };
        };
    };
    accept_friend_share: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор рекомендации */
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
                    "application/json": components["schemas"]["ShareAcceptResult"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    decline_friend_share: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор рекомендации */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Отклонена */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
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
    list_unnamed_friends: {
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
                    "application/json": components["schemas"]["UnnamedFriends"];
                };
            };
        };
    };
    get_friend: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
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
                    "application/json": components["schemas"]["FriendItem"];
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
    remove_friend: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Убран */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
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
    block_friend: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Заблокирован */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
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
    get_friend_diary: {
        parameters: {
            query?: {
                /** @description Фильтр по статусу записей. */
                status?: components["schemas"]["Status"];
                /** @description Курсор из `next_cursor` предыдущей страницы. */
                cursor?: string;
                /** @description Размер страницы, 1..30 (по умолчанию 10). */
                limit?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
            };
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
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
                    "application/json": components["schemas"]["FriendDiary"];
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
    get_friend_history: {
        parameters: {
            query?: {
                cursor?: string;
                limit?: number;
                /** @description Раздел: `anime` (по умолчанию) или `manga`. */
                media?: "anime" | "manga";
            };
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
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
                    "application/json": components["schemas"]["FriendHistory"];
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
    put_friend_prefs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutPrefs"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FriendItem"];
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
    get_friend_profile: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
            };
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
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
                    "application/json": components["schemas"]["PersonProfile"];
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
    send_friend_share: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор связи */
                link_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SendShare"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SendResult"];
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
            /** @description Тайтл недоступен для отправки (share_unavailable) */
            409: {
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
        };
    };
    get_identify_status: {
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
                    "application/json": components["schemas"]["IdentifyStatus"];
                };
            };
            /** @description Функция выключена */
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
    identify_frame: {
        parameters: {
            query?: {
                /** @description Кадр обрезан на устройстве (убраны подписи и интерфейс плеера): только для ответа и статистики. */
                cropped?: boolean;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/octet-stream": number[];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["IdentifyResponse"];
                };
            };
            /** @description Не изображение или слишком большое */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Функция выключена */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Тело больше предела */
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Суточная квота пользователя или очередь поискового сервиса */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Поисковый сервис не отвечает */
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
    list_logins: {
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
                    "application/json": components["schemas"]["Login"][];
                };
            };
            401: {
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
    remove_login: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description `google` или `discord` */
                provider: string;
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
                    "application/json": components["schemas"]["Login"][];
                };
            };
            401: {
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
            /** @description Такой способ не привязан */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Telegram или единственный способ входа */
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
    ack_notify_delivery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description идентификатор уведомления из события */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AckRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AckResult"];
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
    get_notify_settings: {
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
                    "application/json": components["schemas"]["NotifySettings"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    put_notify_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutNotifySettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NotifySettings"];
                };
            };
            /** @description Время не разобрано или вне 0..180 минут */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Тариф не позволяет менять время (feature_disabled) */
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
    list_notify_subscriptions: {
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
                    "application/json": components["schemas"]["Subscriptions"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_title_notify: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
                title_id: number;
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
                    "application/json": components["schemas"]["TitleNotify"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    subscribe_title_notify: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSubscription"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TitleNotify"];
                };
            };
            /** @description Тайтла нет, он скрыт или 18+ */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Тайтл завершён (notify_unavailable) или абзац об озвучке недоступен (dub_unavailable) */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Лимит подписок тарифа (limit_exceeded) */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    unsubscribe_title_notify: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Подписки нет */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_my_profile: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["PersonProfile"];
                };
            };
        };
    };
    get_profile_settings: {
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
                    "application/json": components["schemas"]["ProfileSettings"];
                };
            };
        };
    };
    put_profile_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutProfileSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ProfileSettings"];
                };
            };
        };
    };
    get_recommendations: {
        parameters: {
            query?: {
                /** @description Раздел: аниме (по умолчанию) или манга. У манги нет тегов и настроений: такие фильтры ничего не найдут. */
                media?: "anime" | "manga";
                /** @description Год выхода от (включительно). */
                year_from?: number;
                /** @description Год выхода до (включительно). */
                year_to?: number;
                /** @description Виды тайтлов через запятую (`tv,movie`); не задано — любые. */
                kinds?: string;
                /** @description Идентификаторы жанров через запятую; нужны все указанные. Не задано — любые. */
                genres?: string;
                /** @description Теги каталога через запятую (`isekai,harem`); нужны все указанные. Не задано — любые. */
                tags?: string;
                /** @description Теги через запятую, которых не должно быть у тайтла (`ecchi_free`…). */
                tags_not?: string;
                /** @description Диапазоны уровней тегов-уровней через запятую: `fanservice:2-3,darkness:0-1` (одно число — ровно этот уровень). */
                levels?: string;
                /**
                 * @description Настроение через запятую (`light,romance`): `light` — полегче, `dark` — помрачнее, `romance`, `action`, `deep` — подумать. До четырёх, `light` и `dark`
                 *     вместе нельзя. Сдвигает порядок по тегам-уровням, пул не сужает.
                 */
                moods?: string;
                /** @description Показывать побочные истории; по умолчанию — как в настройке дневника «только основная история». */
                include_side?: boolean;
                /** @description Показывать более ранние части основной истории с бейджем «приквел» (по умолчанию да). */
                include_prequels?: boolean;
                /** @description Показывать тайтлы из «планов» с пометкой (по умолчанию да). */
                include_planned?: boolean;
                /** @description Размер страницы, 1–50 (по умолчанию 20). */
                limit?: number;
                /** @description Смещение, 0–500. */
                offset?: number;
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
                    "application/json": components["schemas"]["Recommendations"];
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
            /** @description Функция выключена */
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
    get_ai_chat: {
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
                    "application/json": components["schemas"]["AiStatus"];
                };
            };
            /** @description Функция выключена */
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
    ask_ai_chat: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AiAsk"];
            };
        };
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AiAnswer"];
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
            /** @description Нет в тарифе */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Функция выключена */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Не подключена ни одна модель */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Исчерпан дневной лимит */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_ai_answer: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description номер вопроса */
                id: string;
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
                    "application/json": components["schemas"]["AiAnswer"];
                };
            };
            /** @description Нет такого вопроса, или ответ уже не хранится */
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
    get_continuations: {
        parameters: {
            query?: {
                /** @description Раздел: аниме (по умолчанию) или манга. */
                media?: "anime" | "manga";
                /** @description Сколько продолжений вернуть, 1–50 (по умолчанию 20). */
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
                    "application/json": components["schemas"]["Continuations"];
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
            /** @description Функция выключена */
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
    list_recommendation_dismissed: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["DismissedList"];
                };
            };
            /** @description Функция выключена */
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
    dismiss_recommendation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Тайтл каталога */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Скрыто */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нет такого тайтла или функция выключена */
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
    restore_recommendation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Тайтл каталога */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Возвращено */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Функция выключена */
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
    get_recommendation_facets: {
        parameters: {
            query?: {
                /** @description `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). */
                media?: "anime" | "manga";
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
                    "application/json": components["schemas"]["Facets"];
                };
            };
            /** @description Функция выключена */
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
    get_on_hold: {
        parameters: {
            query?: {
                /** @description Сколько записей вернуть, 1–50 (по умолчанию 20). */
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
                    "application/json": components["schemas"]["OnHoldTitles"];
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
            /** @description Функция выключена */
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
    get_recommendation_taste: {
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
                    "application/json": components["schemas"]["TasteSummary"];
                };
            };
            /** @description Функция выключена */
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
    get_recommendation_taste_export: {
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
                    "application/json": components["schemas"]["TasteExport"];
                };
            };
            /** @description Функция выключена */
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
    get_referrals: {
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
                    "application/json": components["schemas"]["ReferralInfo"];
                };
            };
            401: {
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
    get_schedule: {
        parameters: {
            query?: {
                /** @description Первый день окна (`YYYY-MM-DD`, в часовом поясе пользователя); по умолчанию сегодня. */
                from?: string;
                /** @description Последний день окна включительно; по умолчанию `from` + 6 дней. Окно не длиннее 31 дня. */
                to?: string;
                /** @description Только один вид события: `air_jp` (эфир в Японии) или `dub_ru` (русская озвучка). */
                kind?: components["schemas"]["ScheduleKind"];
                /** @description `mine` (по умолчанию) — «Смотрю» и подписки, `catalog` — всё расписание каталога. */
                scope?: "mine" | "catalog";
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
                    "application/json": components["schemas"]["Schedule"];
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
        };
    };
    put_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Settings"];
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
            401: {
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
    get_speech_status: {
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
                    "application/json": components["schemas"]["SpeechStatus"];
                };
            };
            /** @description Серверное распознавание выключено */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Сервис недоступен */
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
    transcribe_speech: {
        parameters: {
            query: {
                /** @description Один код языка из ответа GET /v1/me/speech. */
                lang: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/octet-stream": number[];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Transcript"];
                };
            };
            /** @description Неверный язык или формат записи */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Серверное распознавание выключено */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Слишком длинная запись */
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Превышен лимит или занята очередь */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Сервис недоступен */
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
    post_usage: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Ключ лимитной фичи */
                key: string;
            };
            cookie?: never;
        };
        /** @description Тело можно не передавать: по умолчанию 1 единица */
        requestBody: {
            content: {
                "application/json": components["schemas"]["UsageRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UsageResult"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description feature_disabled или нет прав */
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
            /** @description limit_exceeded или rate_limited */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    put_site_verdict: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description id проверки (`site_id` из события `moderation.site_review`) */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutVerdict"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SiteReview"];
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
    by_charge: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description telegram_payment_charge_id */
                charge_id: string;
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
                    "application/json": components["schemas"]["PaymentLookup"];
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
    create_invoice: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["InvoiceRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invoice"];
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
            /** @description Нужен scope payments */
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
            /** @description already_subscribed */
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
    pre_checkout: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PreCheckoutRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PreCheckoutDecision"];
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
    refund: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RefundRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RefundResult"];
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
    subscription: {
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
                    "application/json": components["schemas"]["PaymentSubscription"];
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
    auto_renew: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AutoRenewRequest"];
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
    successful: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SuccessfulPaymentRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RecordedPayment"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description payment_invalid: платёж сохранён для ручного разбора */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    ping: {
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
                    "application/json": components["schemas"]["Pong"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    list_plans: {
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
                    "application/json": components["schemas"]["PlanInfo"][];
                };
            };
            401: {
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
    get_public_appearance: {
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_character: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id персонажа в каталоге */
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
                    "application/json": components["schemas"]["CharacterCard"];
                };
            };
            /** @description Нет такого персонажа (или все его тайтлы скрыты) */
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
        };
    };
    csp_report: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Отчёт браузера (JSON) */
        requestBody: {
            content: {
                "application/csp-report": string;
            };
        };
        responses: {
            /** @description Принято (или отброшено) */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_franchise: {
        parameters: {
            query?: {
                /** @description Только основная история (по умолчанию да): по признаку из каталога, источник не спрашиваем. */
                main_only?: boolean;
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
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
                    "application/json": components["schemas"]["FranchiseView"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_index_now_key: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Ключ */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": unknown;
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
        };
    };
    get_public_character_page: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id персонажа в каталоге */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description HTML-фрагмент или пустая строка */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/html": unknown;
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
        };
    };
    get_public_home_page: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description HTML-фрагмент */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/html": unknown;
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
        };
    };
    get_public_shelf_page: {
        parameters: {
            query: {
                /** @description Адрес страницы на сайте без первой черты: `anime`, `anime/season/winter-2027`, `manga/genre/fantasy`. */
                address: string;
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description HTML-фрагмент или пустая строка */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/html": unknown;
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
        };
    };
    get_public_title_page: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description Раздел адреса; тайтл другого раздела — как отсутствующий */
                media: "anime" | "manga";
                /** @description id тайтла в каталоге */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description HTML-фрагмент или пустая строка */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/html": unknown;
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
        };
    };
    get_public_plans: {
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
                    "application/json": components["schemas"]["PlanInfo"][];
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
        };
    };
    get_public_schedule: {
        parameters: {
            query?: {
                /** @description Любой день нужной недели (`YYYY-MM-DD`); по умолчанию — текущая. Открыты восемь недель назад и четыре вперёд. */
                from?: string;
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["PublicWeek"];
                };
            };
            /** @description Неделя за пределами открытых */
            400: {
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
        };
    };
    get_public_selection: {
        parameters: {
            query?: {
                media?: components["schemas"]["MediaType"];
                /** @description Слова жанров через запятую (`fantasy,romance`), до шести; тайтл подходит, если есть все. */
                genres?: string;
                /** @description Период выхода: два месяца включительно, `2020-01..2022-12`. Целые кварталы считаются сезонами. */
                period?: string;
                /** @description С какого места продолжить список. */
                offset?: number;
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["CatalogShelf"];
                };
            };
            /** @description Незнакомый жанр, слишком много жанров или непонятный период */
            400: {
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_shelf: {
        parameters: {
            query: {
                /** @description Адрес страницы на сайте без первой черты: `anime`, `anime/season/winter-2027`, `manga/genre/fantasy`. */
                address: string;
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["CatalogShelf"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_shelves: {
        parameters: {
            query: {
                media: components["schemas"]["MediaType"];
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["Shelves"];
                };
            };
            /** @description Манга выключена */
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
        };
    };
    get_public_sitemap: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description XML карты сайта */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/xml": unknown;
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_sitemap_file: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Раздел */
                section: components["schemas"]["SitemapSection"];
                /** @description Номер файла раздела, с единицы */
                number: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description XML карты сайта */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/xml": unknown;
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
        };
    };
    get_public_sources: {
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
                    "application/json": components["schemas"]["PublicSource"][];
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
        };
    };
    get_public_popular: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["PopularTitles"];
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
        };
    };
    search_public_titles: {
        parameters: {
            query: {
                /** @description Строка поиска: 2..100 знаков. */
                q: string;
                /** @description Раздел, в котором ищем. */
                media?: components["schemas"]["MediaType"];
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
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
                    "application/json": components["schemas"]["FoundTitles"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_title: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["TitleCard"];
                };
            };
            /** @description Нет такого тайтла (или он скрыт, или 18+) */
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
        };
    };
    get_public_title_answers: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["TitleAnswers"];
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_public_title_characters: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["TitleCharacters"];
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
        };
    };
    get_public_title_similar: {
        parameters: {
            query?: {
                /** @description `en` — английские названия, описания и слова; по умолчанию русские. */
                lang?: components["schemas"]["Lang"];
            };
            header?: never;
            path: {
                /** @description id тайтла в каталоге */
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
                    "application/json": components["schemas"]["SimilarTitles"];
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
        };
    };
    get_visit_choice: {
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
                    "application/json": components["schemas"]["VisitChoice"];
                };
            };
        };
    };
    put_visit_choice: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VisitChoiceBody"];
            };
        };
        responses: {
            /** @description Сохранено */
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
    record_visit: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VisitBody"];
            };
        };
        responses: {
            /** @description Принято (или отброшено) */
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
    get: {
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_channel: {
        parameters: {
            query?: {
                /** @description Посты старше этого номера (`next` предыдущей страницы). */
                before?: number;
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
                    "application/json": components["schemas"]["ChannelFeed"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_digest_titles: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Номер сообщения дайджеста */
                message_id: number;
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
                    "application/json": components["schemas"]["DigestTitles"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Такого дайджеста в канале нет */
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
    site_news: {
        parameters: {
            query?: {
                /** @description 1..=50, по умолчанию 20. */
                limit?: number;
                offset?: number;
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
                    "application/json": components["schemas"]["StoryPage"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_popular: {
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
                    "application/json": components["schemas"]["PopularToday"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_random: {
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
                    "application/json": components["schemas"]["RandomTitles"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_stories: {
        parameters: {
            query?: {
                /** @description 1..=50, по умолчанию 20. */
                limit?: number;
                offset?: number;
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
                    "application/json": components["schemas"]["StoryPage"];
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
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    site_story: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description 1–64 символа a-z, 0-9 и дефис */
                slug: string;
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
                    "application/json": components["schemas"]["Story"];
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
            401: {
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
    support_recipient: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupportAnswer"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupportRecipient"];
                };
            };
            /** @description Нужен scope support */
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
    support_message: {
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
                    "application/json": components["schemas"]["SupportThread"];
                };
            };
            /** @description Нужен scope support */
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
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    add_support_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupportPost"];
            };
        };
        responses: {
            /** @description Сохранено */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нужен scope support */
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
    put_support_topic: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSupportTopic"];
            };
        };
        responses: {
            /** @description Сохранено */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нужен scope support */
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
    put_support_status: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Топик человека */
                topic_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSupportStatus"];
            };
        };
        responses: {
            /** @description Сохранено */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Нужен scope support */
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
}
