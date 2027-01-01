// Админский API для приложения администратора.
// Файл создаёт `make gen` (web/packages/api/scripts/gen.mjs). Руками не правим.

export interface paths {
    "/v1/admin/achievements/art/{icon_id}/{rarity}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Картинка награды с загруженной иконкой для админки (то же, что отдаёт сайт, но по админской сессии). */
        get: operations["admin_achievement_art"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/achievements/frames": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["achievement_frames"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/achievements/icons": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Загрузить иконку награды: тело запроса — квадратный PNG, JPEG или WebP от 512 до 4096 px (редактор делает 1024×1024). Сервер режет
         *     его на уровни 128, 256, 512 и 1024 (не больше исходника) и возвращает `id` для правила (`icon: "custom"`, `icon_id`).
         */
        put: operations["upload_achievement_icon"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/achievements/rules": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Правила секретных наград: за что и как выдаются, редкость и иконка. */
        get: operations["achievement_rules"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/achievements/rules/{code}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Создать или изменить правило. Удаления нет: правило выключают (`enabled: false`), выданное остаётся. Изменение пишется в аудит. */
        put: operations["put_achievement_rule"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/achievements/titles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Поиск тайтлов в каталоге для правил: название, внешний id Shikimori и франшиза. */
        get: operations["achievement_titles"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние арены: хватает ли моделей и сколько ходов осталось на сегодня. */
        get: operations["arena_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/battles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Последние диалоги; названия моделей только у оценённых. */
        get: operations["arena_list_battles"];
        put?: never;
        /**
         * Начать диалог: две случайные модели отвечают на запрос, их названия скрыты до оценки; если подключена одна модель — одиночный диалог.
         *     Характер маскота выбирается для диалога.
         */
        post: operations["arena_start_battle"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/battles/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Диалог целиком; расходы и названия моделей показываются после оценки. */
        get: operations["arena_get_battle"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/battles/{id}/turns": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Следующий ход: каждая модель продолжает свой собственный разговор. */
        post: operations["arena_battle_turn"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/battles/{id}/vote": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Оценить диалог вслепую: раскрывает модели, расходы и закрывает диалог. */
        post: operations["arena_battle_vote"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/connections": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["llm_connections"];
        put: operations["llm_connection_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/digest-model": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["llm_digest_model"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/frames": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Последний набор: кадры, отметки владельца, а после опроса ещё и выбор моделей с итогами. */
        get: operations["frame_test"];
        put?: never;
        /** Собрать новый набор: десять тайтлов по двенадцать кадров. Прошлый набор остаётся в базе, но больше не показывается. */
        post: operations["create_frame_test"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/frames/pickers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Кто выбирает кадры для постов канала. `main: null` — снова лучшие по последней проверке. */
        put: operations["put_frame_pickers"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/frames/{id}/ask": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Спросить модели. Отвечают в фоне, ход виден в наборе; повторный запуск спрашивает только то, на что ответа нет. */
        post: operations["ask_frame_models"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/frames/{id}/marks/{frame}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Отметить кадр. После опроса моделей отметки закрыты: иначе их ответы повлияли бы на оценку. */
        put: operations["put_frame_mark"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/frames/{id}/pictures/{frame}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Уменьшенный кадр (JPEG). Кадр набора не меняется, поэтому браузер хранит его сутки. */
        get: operations["frame_picture"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Настройки арены: усилие Claude по моделям. */
        get: operations["arena_settings"];
        /** Задать усилие модели (`null` возвращает умолчание). Действует на новые диалоги; в уже начатых усилие не меняется. */
        put: operations["arena_put_setting"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/site-guard": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Выбрать модель, которая проверяет вопросы в чате сайта до основной; `null` выключает проверку. */
        put: operations["arena_put_site_guard"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/site-model": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Выбрать модель ИИ-подбора на сайте: одна на всех пользователей, действует на следующие вопросы. */
        put: operations["arena_put_site_model"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/stats": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Сводка по моделям: исходы оценённых диалогов, стоимость, задержка, доля кэша. */
        get: operations["arena_stats"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/arena/usage": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["llm_usage"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/catalog/franchise-coverage": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Охват франшиз в каталоге: сколько тайтлов во франшизах, сколько одиночных и у скольких не известна побочность. */
        get: operations["admin_franchise_coverage"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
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
    "/v1/admin/catalog/providers/{code}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Включить или выключить источник каталога на ходу. Переключатель сильнее `CATALOG_PROVIDERS`, но не сильнее политики источников и учётных
         *     данных: недопущенный или без ключа источник включить нельзя (`409`). API и воркер подхватывают изменение за секунды.
         */
        put: operations["admin_provider_switch"];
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
    "/v1/admin/catalog/vibix": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Текущие параметры синхронизации каталога видео. */
        get: operations["admin_vibix_settings"];
        /** Изменить частоту и размер страниц без перезапуска воркера. */
        put: operations["admin_save_vibix_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/channel/digest": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_digest"];
        put: operations["admin_save_digest"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/channel/digest/publish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_publish_digest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/channel/digest/test": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_test_digest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/channel/digest/update": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_update_digest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/csp-reports": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Сводка нарушений CSP по сигнатурам: свежие сверху (до 200). Шум расширений сюда не попадает. */
        get: operations["admin_csp_reports"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_editorial"];
        put: operations["admin_editorial_save"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/generate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_editorial_generate"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_editorial_history"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/memory": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_mascot_memory"];
        put?: never;
        post: operations["admin_mascot_forget"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/note": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_editorial_note"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/publish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_editorial_publish"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_editorial_remove"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/schedule": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_channel_schedule"];
        put: operations["admin_save_channel_schedule"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/topics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_editorial_topics"];
        put?: never;
        post: operations["admin_editorial_topics_more"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/topics/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["admin_editorial_topic"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/editorial/withdraw": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_editorial_withdraw"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/features": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Функции, которые переключаются из админки, и их состояние. */
        get: operations["admin_features"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/features/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Включить или выключить функцию на ходу; `null` возвращает значение из `.env`. Изменение пишется в аудит, API и воркер подхватывают его за секунды. */
        put: operations["admin_feature_switch"];
        post?: never;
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
    "/v1/admin/opinions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние текстов и доступные модели. */
        get: operations["opinions_overview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/approve": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Одобрить все черновики, к которым у проверки нет замечаний. */
        post: operations["opinions_approve_clean"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/bulk": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Одно действие над несколькими текстами: одобрить, убрать с сайта, переписать, удалить или отдать другому маскоту. */
        post: operations["opinions_bulk"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Оценка запуска: сколько тайтлов и текстов, примерная цена. Ничего не тратит. */
        get: operations["opinions_preview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Последние запуски. */
        get: operations["opinions_list_runs"];
        put?: never;
        /** Запустить генерацию: самые популярные тайтлы без текста. Идёт в фоне. */
        post: operations["opinions_start_run"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/runs/{id}/stop": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Остановить запуск. Написанное остаётся. */
        post: operations["opinions_stop_run"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/texts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Тексты в одном состоянии, популярные тайтлы сначала. */
        get: operations["opinions_list_texts"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/opinions/texts/{title_id}/{lang}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Сохранить текст и решение: одобрить, оставить черновиком или отклонить. */
        put: operations["opinions_save_text"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/overview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Сводка для «Обзора»: пользователи, деньги (Stars), каталог, очередь событий, регистрации и оплаты за 14 дней. */
        get: operations["overview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/passkeys": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Ключи администратора. */
        get: operations["admin_passkeys_list"];
        put?: never;
        /** Добавление ключа (шаг 2): проверяет ответ браузера и сохраняет ключ. Не больше 10 ключей на администратора. */
        post: operations["admin_passkeys_add"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/passkeys/options": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Параметры для добавления ключа (шаг 1): вызов, RP и уже зарегистрированные ключи, чтобы не заводить один и тот же дважды. */
        post: operations["admin_passkeys_options"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/passkeys/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Удаление своего ключа. Не осталось ни одного — сессию админки снова можно открыть подтверждением входа на сайт. */
        delete: operations["admin_passkeys_remove"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Платежи: фильтры по статусу, аномалиям, плательщику и id платежа Telegram; итоги по всем платежам. */
        get: operations["payments_list"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/recommendations/co-watch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** «С этим смотрят» (пилот): сколько тайтлов дневника вошедшего администратора уже получили списки похожих Shikimori. */
        get: operations["get_co_watch_status"];
        put?: never;
        /** Запускает загрузку списков «с этим смотрят» из Shikimori для тайтлов дневника и франшиз дневника (сотни запросов, в фоне; свежие списки не перезапрашиваются). */
        post: operations["start_co_watch"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/recommendations/evaluation": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Офлайн-оценка подбора на дневнике вошедшего администратора: каждая франшиза истории по очереди убирается, модель пересчитывается по остальным, и смотрим, на каком
         *     месте среди каталога оказалась убранная; рядом простые правила (случайно, популярность, оценка каталога). Считается несколько секунд.
         */
        get: operations["get_recommendation_evaluation"];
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
    "/v1/admin/site/stories": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Все истории, включая черновики и архив, по времени изменения. */
        get: operations["admin_stories"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/site/stories/{slug}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Предпросмотр истории в любом состоянии. */
        get: operations["admin_story"];
        /** Создать или заменить историю. Для публикации задать published, для снятия archived. */
        put: operations["admin_put_story"];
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
    "/v1/admin/system": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние системы: версия и аптайм API, размер базы и крупнейшие таблицы, миграции, очередь событий, Redis. */
        get: operations["system"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Состояние разметки: версия словаря, доступные модели, суточный остаток. */
        get: operations["tags_overview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/batch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Запустить боевую разметку каталога пакетом (Batch API, половина цены): компактный ответ, только теги. Идёт в фоне, результаты приходят от минут до суток. */
        post: operations["tags_start_batch"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/batch/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Предпросмотр боевой разметки: сколько тайтлов уйдёт в пакет и примерно сколько это стоит. */
        get: operations["tags_batch_preview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/manual/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Внести ответ модели: разбирается строго по словарю версии и сохраняется прогоном `manual:<метка>`. */
        post: operations["tags_manual_import"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/manual/instructions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Инструкция для ручной разметки: вставляется в чат с моделью один раз перед первой порцией (когда API поставщика недоступен). */
        get: operations["tags_manual_instructions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/manual/next": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Следующая порция карточек для ручной разметки: ещё не размеченные тайтлы выборки, самые популярные первыми. */
        get: operations["tags_manual_next"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/runs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Последние прогоны. */
        get: operations["tags_list_runs"];
        put?: never;
        /** Запустить прогон: модель размечает выборку (тайтлы из вашего дневника и случайные популярные). Идёт в фоне, прогресс виден в списке. */
        post: operations["tags_start_run"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/runs/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Прогон: счётчики и стоимость (обновляются, пока он идёт). */
        get: operations["tags_get_run"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/runs/{id}/metrics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Метрики прогона: точность по вашей проверке, доля «неизвестно» и «по памяти», стоимость, согласованность с другим прогоном и польза тегов для
         *     предсказания ваших оценок против одних жанров.
         */
        get: operations["tags_run_metrics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/runs/{id}/titles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Тайтлы прогона с тегами для проверки; знакомые из дневника идут первыми. */
        get: operations["tags_review_page"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/tags/runs/{id}/titles/{title_id}/review": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Сохранить проверку тайтла: неверные теги и «чего не хватает». Неотмеченные теги считаются верными. */
        put: operations["tags_review_save"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/users": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Пользователи: поиск по Telegram id, имени и @нику, фильтры, страницы. В ответе же счётчики для чипов фильтров. */
        get: operations["users_list"];
        put?: never;
        post?: never;
        delete?: never;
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
    "/v1/admin/users/{telegram_id}/achievements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Полная коллекция пользователя, включая закрытые секреты и ручные решения. */
        get: operations["user_achievements"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/users/{telegram_id}/achievements/{code}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Выдать, отозвать или вернуть автоматический расчёт в заданном периоде. Повтор безопасен. */
        put: operations["set_user_achievement"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/users/{telegram_id}/block": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Заблокировать пользователя: на любой его запрос (бот, сайт) отвечает `403 account_blocked`, сессии сайта сбрасываются, вход закрыт.
         *     Причина обязательна и пишется в аудит. Повтор на уже заблокированном ничего не меняет (`changed: false`).
         */
        post: operations["user_block"];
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
    "/v1/admin/users/{telegram_id}/unblock": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Разблокировать пользователя. Причина обязательна и пишется в аудит. */
        post: operations["user_unblock"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/visits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Журнал визитов, новые первыми. */
        get: operations["admin_visits"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/visits/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Визиты за период таблицей CSV, строка на визит: для сверки с отчётами поисковиков. */
        get: operations["admin_visit_export"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/visits/report": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Сводка посещений за период: числа со сравнением, дни и часы, источники, страницы, устройства, путь гостя и возвращаемость. */
        get: operations["admin_visit_report"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/admin/visits/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Что было внутри визита и другие визиты того же посетителя. */
        get: operations["admin_visit"];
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
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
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
        AchievementAction: "grant" | "revoke" | "reset";
        AchievementChange: {
            changed: boolean;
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
            blocked_at?: string | null;
            /** @description Причина последней блокировки (у заблокированного пользователя) и когда это произошло. */
            blocked_reason?: string | null;
            /** Format: date-time */
            created_at: string;
            display_name?: string | null;
            /**
             * Format: int64
             * @description Чем называть человека в остальных ручках админки: Telegram id, а без Telegram — минус `user_id`.
             */
            key: number;
            language: string;
            /** @description Способы входа: `telegram`, `google`, `discord`. */
            logins: string[];
            /** @description Последние 20 платежей. */
            payments: components["schemas"]["PaymentBrief"][];
            plan: components["schemas"]["PlanState"];
            status: string;
            subscriptions: components["schemas"]["SubscriptionInfo"][];
            /**
             * Format: int64
             * @description Нет — Telegram не привязан.
             */
            telegram_id?: number | null;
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
        ApprovedCount: {
            /** Format: int64 */
            approved: number;
        };
        ArenaBattle: {
            /** @description Диалог можно продолжить: оценки нет и лимит ходов не исчерпан. */
            can_continue: boolean;
            /** Format: date-time */
            created_at: string;
            /** Format: int64 */
            id: number;
            reveal?: components["schemas"]["ArenaReveal"] | null;
            /** @description Одиночный диалог: подключена одна модель, отвечает только сторона «A», оценка — `good` или `bad`. */
            solo: boolean;
            turns: components["schemas"]["ArenaTurn"][];
            /** @description Сравнение: `a`, `b`, `tie` (одинаково хороши) или `bad` (обе плохие); одиночный диалог: `good` или `bad`; `null` — оценки ещё нет. */
            vote?: string | null;
        };
        ArenaBattleList: {
            items: components["schemas"]["ArenaBattleListItem"][];
        };
        ArenaBattleListItem: {
            /** Format: date-time */
            created_at: string;
            first_prompt: string;
            /** Format: int64 */
            id: number;
            model_a?: string | null;
            model_b?: string | null;
            /** Format: int64 */
            turns: number;
            vote?: string | null;
        };
        ArenaModelSetting: {
            /** @description `low`, `medium`, `high`, `xhigh`, `max`; `null` — умолчание модели. */
            effort?: string | null;
            model: string;
            provider: string;
            /** @description У поставщика есть настройка усилия (у Gemini нет). */
            supports_effort: boolean;
        };
        ArenaModelStats: {
            /**
             * Format: double
             * @description Средняя стоимость хода, доллары; `null` — цена неизвестна.
             */
            avg_cost?: number | null;
            /** Format: double */
            avg_latency_ms?: number | null;
            /** Format: double */
            avg_output_tokens?: number | null;
            /**
             * Format: int64
             * @description Диалоги, где обе модели плохи (у одиночного диалога — ответ плохой).
             */
            bad: number;
            /**
             * Format: int64
             * @description Оценённых диалогов с этой моделью.
             */
            battles: number;
            /**
             * Format: double
             * @description Доля входных токенов, прочитанных из кэша: ноль на повторных запросах значит, что кэширование не работает.
             */
            cache_share?: number | null;
            /** @description Усилие Claude у этой модели в этих диалогах (`null` — умолчание модели или настройки нет). */
            effort?: string | null;
            /**
             * Format: int64
             * @description Ходов, где модель не ответила (ошибка поставщика).
             */
            errors: number;
            /**
             * Format: int64
             * @description Одиночные диалоги, оценённые «хорошо».
             */
            good: number;
            /** Format: int64 */
            losses: number;
            model: string;
            /** @description Версия системного промпта, на которой сыграны эти диалоги. */
            prompt_version: string;
            /** Format: int64 */
            ties: number;
            /** Format: int64 */
            wins: number;
        };
        /** @description Названия моделей: после оценки, а у одиночного диалога сразу (сравнивать не с чем). */
        ArenaReveal: {
            /** @description Усилие Claude у сторон (`null` — умолчание модели или у модели нет такой настройки). */
            effort_a?: string | null;
            effort_b?: string | null;
            model_a: string;
            /** @description `null` у одиночного диалога. */
            model_b?: string | null;
        };
        ArenaSettings: {
            models: components["schemas"]["ArenaModelSetting"][];
            /** @description Модель, которая проверяет вопросы в чате сайта до основной: выбранная в админке, иначе самая дешёвая DeepSeek; `null` — проверки нет. */
            site_guard?: string | null;
            /** @description Модель ИИ-подбора на сайте (одна на всех пользователей): выбранная в админке или, пока не выбрана, первая подключённая; `null` — моделей нет. */
            site_model?: string | null;
        };
        /** @description Ответ одной стороны. */
        ArenaSide: {
            /** @description Ошибка поставщика (вместо ответа): сбой одной стороны ход не отменяет. */
            error?: string | null;
            text?: string | null;
        };
        /** @description Расходы стороны за один ход (раскрываются после оценки). */
        ArenaSideCost: {
            /**
             * Format: double
             * @description Доллары; `null` — цена модели неизвестна.
             */
            cost?: number | null;
            /** Format: int32 */
            latency_ms?: number | null;
            usage?: components["schemas"]["Usage"] | null;
        };
        ArenaStartBody: {
            /**
             * @description Из каких подключённых моделей выбирать (id из настроек арены): не задано — из всех; одна — одиночный диалог с ней; две и больше —
             *     случайная пара из них вслепую.
             */
            models?: string[];
            persona?: components["schemas"]["Mascot"] | null;
            /** @description Запрос владельца, до 4000 знаков. */
            text: string;
        };
        ArenaStats: {
            models: components["schemas"]["ArenaModelStats"][];
        };
        /** @description Состояние арены. */
        ArenaStatus: {
            /** Format: int64 */
            max_turns_per_battle: number;
            /** @description Сколько моделей подключено (названия не раскрываются: это ломает слепой тест). */
            models: number;
            /** @description Характеры маскота, которые можно выбрать для нового диалога (первый — по умолчанию); подписи — у клиента. */
            personas: components["schemas"]["Mascot"][];
            /** @description Подключена ли хоть одна модель. */
            ready: boolean;
            /** @description Модель одна: диалоги одиночные (отвечает одна модель, оценка «хорошо»/«плохо»), сравнения нет. */
            solo: boolean;
            /**
             * Format: int64
             * @description Сколько ходов осталось на сегодня.
             */
            turns_left_today: number;
        };
        ArenaTextBody: {
            /** @description Запрос владельца, до 4000 знаков. */
            text: string;
        };
        ArenaTurn: {
            a: components["schemas"]["ArenaSide"];
            b: components["schemas"]["ArenaSide"];
            cost_a?: components["schemas"]["ArenaSideCost"] | null;
            cost_b?: components["schemas"]["ArenaSideCost"] | null;
            /** Format: date-time */
            created_at: string;
            /** Format: int32 */
            idx: number;
            prompt: string;
        };
        ArenaVoteBody: {
            /** @description Сравнение: `a`, `b`, `tie` (одинаково хороши) или `bad` (обе плохие); одиночный диалог: `good` или `bad`. */
            vote: string;
        };
        AskFrameModels: {
            /** @description Подключённые модели (id из настроек арены), от одной до четырёх. */
            models: string[];
        };
        BatchPreview: {
            /**
             * Format: double
             * @description Оценка расхода, доллары; `null`, если цена модели неизвестна. Это прикидка, точный расход покажет прогон.
             */
            estimated_cost?: number | null;
            /**
             * Format: int64
             * @description Сколько тайтлов выборки не размечено и в разметку больше не идут: они дважды закончились ошибкой разбора ответа (временные сбои не считаются).
             */
            given_up: number;
            /**
             * Format: int64
             * @description Потолок тайтлов за один запуск.
             */
            max_titles: number;
            /**
             * Format: int64
             * @description Сколько всего видимых тайтлов ещё не размечено боевым прогоном (до потолка запуска).
             */
            pending_total: number;
            /**
             * Format: int64
             * @description Сколько тайтлов уйдёт в разметку.
             */
            titles: number;
        };
        BlockResult: {
            /** @description Операция что-то изменила; повтор на уже заблокированном (или уже обычном) пользователе — `false`. */
            changed: boolean;
            /** @description Статус после операции: `blocked` или `active`. */
            status: string;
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
        ChannelSchedule: {
            authors: string[];
            /**
             * Format: int32
             * @description Сколько публикаций не утомляет подписчиков: за день и за неделю.
             */
            day_load: number;
            models: string[];
            outlook: components["schemas"]["RubricOutlook"][];
            plan: components["schemas"]["SchedulePlan"];
            /** @description Уже вышло на этой неделе по дням с понедельника, вместе с постами вне расписания. */
            published: number[];
            /**
             * Format: date
             * @description Сегодня по Москве.
             */
            today: string;
            /** Format: int32 */
            week_load: number;
        };
        CoWatchStatus: {
            /** Format: int64 */
            failed: number;
            /**
             * Format: int64
             * @description Из них списки загружены (не старше 30 дней).
             */
            fetched: number;
            last_error?: string | null;
            /**
             * Format: int64
             * @description Связей «тайтл → похожий тайтл каталога» у тайтлов дневника.
             */
            links: number;
            /** Format: int64 */
            processed: number;
            /**
             * Format: int64
             * @description Текущая или последняя загрузка (с запуска API): тайтлов в очереди, обработано (с ошибкой или без) и ошибок; текст последней ошибки.
             */
            queued: number;
            /** @description Идёт ли загрузка сейчас. */
            running: boolean;
            /** @description Загрузка остановлена раньше времени: несколько тайтлов подряд закончились ошибкой (источник отказывает). */
            stopped: boolean;
            /**
             * Format: int64
             * @description Тайтлов в дневнике и франшизах дневника, у которых есть id Shikimori.
             */
            titles: number;
            /**
             * Format: int64
             * @description Из загруженных — с непустым списком.
             */
            with_list: number;
        };
        Connection: {
            endpoint: string;
            from_env: boolean;
            id: string;
            /** @description Последние четыре знака ключа, чтобы отличить один от другого. */
            key_tail: string;
            models: string[];
            /** @description Цены по названию модели у поставщика. */
            prices: {
                [key: string]: components["schemas"]["ModelPrice"];
            };
            protocol: string;
        };
        Connections: {
            digest_model?: string | null;
            items: components["schemas"]["Connection"][];
            writable: boolean;
        };
        /** @description Строка сводки для админки. */
        CspReport: {
            /** @description Что заблокировано: `inline`, `eval`, `data`, `blob` или origin чужого адреса. */
            blocked: string;
            /** Format: int64 */
            count: number;
            /** @description Нарушенная директива (`script-src-elem`, `frame-src`…). */
            directive: string;
            /** Format: date-time */
            first_seen: string;
            /** Format: int64 */
            id: number;
            /** Format: date-time */
            last_seen: string;
            /** @description Начало кода, который не исполнился (до 80 знаков). */
            sample: string;
            /** @description Раздел сайта: первый сегмент пути страницы. */
            section: string;
            /** @description Origin файла, из которого сработало, если браузер его сообщил. */
            source: string;
        };
        CspReportList: {
            items: components["schemas"]["CspReport"][];
        };
        /** @description Запросы к источнику за один день (UTC). */
        DayCalls: {
            /**
             * Format: int64
             * @description Запросы, на которые ждёт пользователь (поиск, карточка, франшиза).
             */
            api: number;
            /** @description Дата `YYYY-MM-DD`. */
            day: string;
            /**
             * Format: int64
             * @description Фоновая синхронизация и импорт.
             */
            worker: number;
        };
        DayCount: {
            /** Format: int64 */
            count: number;
            /** Format: date */
            day: string;
            /**
             * Format: int64
             * @description Сумма Stars за день (для платежей); у регистраций ноль.
             */
            stars: number;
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
        DigestModel: {
            model?: string | null;
        };
        DigestPlan: {
            mode: components["schemas"]["EditorialMode"];
            /**
             * Format: int32
             * @description Время выхода, минуты от полуночи по Москве.
             */
            publish_minute: number;
        };
        DigestPublish: {
            /** @description Автор, если выпуск ещё не собран; пусто — маскот дня. */
            author?: string | null;
        };
        DigestSettings: {
            enabled: boolean;
        };
        DigestStatus: {
            /** @description Выходит сам, если превью не отклонили. */
            auto: boolean;
            daily_state?: string | null;
            enabled: boolean;
            preview?: string | null;
            /**
             * Format: int32
             * @description Время выхода, минуты от полуночи по Москве.
             */
            publish_minute: number;
            test_generated: boolean;
            /** Format: int32 */
            test_seconds?: number | null;
            test_state?: string | null;
        };
        DigestTest: {
            author?: string | null;
            /** Format: date */
            day?: string | null;
        };
        DigestUpdate: {
            /** @description Написать реплику заново; иначе обновляется только расписание. */
            rewrite: boolean;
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
        /** @enum {string} */
        EditorialChannel: "anime" | "manga";
        EditorialFact: {
            fact: string;
            /** @description Дословный отрывок источника, на котором держится факт. */
            quote: string;
        };
        EditorialGenerate: {
            /** Format: date */
            day?: string | null;
            /** @description Вне расписания: готовый выпуск уходит в канал сразу, без превью в чате модерации. */
            now?: boolean;
            test: boolean;
        };
        /** @enum {string} */
        EditorialMode: "manual" | "moderated" | "auto";
        EditorialNote: {
            author?: string | null;
            /** @description В какой канал. */
            channel?: components["schemas"]["EditorialChannel"];
            headline: string;
            section: components["schemas"]["NoteSection"];
            /** @description Первоисточник: `https://…`. */
            source?: string | null;
            test: boolean;
            /** @description Готовый текст с разметкой Telegram или, если `voice`, заметки с фактами. */
            text: string;
            /**
             * Format: int64
             * @description Тайтл каталога: постер на обложку и ссылка на страницу.
             */
            title_id?: number | null;
            /** @description Пересказать голосом маскота выбранной в настройках моделью. Без модели выходит исходный текст. */
            voice: boolean;
        };
        EditorialPost: {
            author: string;
            caption: string;
            /** Format: date-time */
            created_at: string;
            /** Format: date */
            day: string;
            /** @description Пост есть в канале, и его можно оттуда удалить. */
            deletable: boolean;
            /** @description Поста в канале больше нет. */
            deleted: boolean;
            /**
             * Format: int32
             * @description Сколько секунд идёт подготовка; пусто — не готовится.
             */
            elapsed?: number | null;
            /** @description Текст написала модель, а не шаблон. */
            generated: boolean;
            /** Format: int64 */
            id: number;
            /** Format: int32 */
            message_id?: number | null;
            /** @description Модель, которой поручен текст; пусто — без модели или неизвестна. */
            model?: string | null;
            /** @description Выпуск ждёт решения: его можно опубликовать сразу. */
            publishable: boolean;
            reaction?: components["schemas"]["Reaction"] | null;
            /** @description Почему версия не вышла: `preparation`, `delivery`, `facts`, `unconfirmed`, `expired`, `voice`, `withdrawn`. */
            reason?: string | null;
            /** @description Версию ещё можно убрать из очереди. */
            removable: boolean;
            /** @description Удаление из админки: `asked` — ждёт бота, `refused` — Telegram не разрешил. */
            removal?: string | null;
            /** Format: int32 */
            revision: number;
            rubric?: components["schemas"]["EditorialRubric"] | null;
            state: components["schemas"]["EditorialState"];
            test: boolean;
            verdict?: components["schemas"]["ReactionVerdict"] | null;
        };
        EditorialRemoval: {
            /**
             * Format: int32
             * @description Номер сообщения в канале.
             */
            message_id: number;
        };
        /** @enum {string} */
        EditorialRubric: "binge" | "details" | "focus" | "hidden" | "manga_after" | "manga_chapters" | "manga_details" | "manga_hidden" | "manga_microscope" | "manga_news" | "manga_note" | "manga_recap" | "manga_thoughts" | "manga_weekend" | "microscope" | "news" | "note" | "recap" | "thoughts" | "weekend";
        EditorialSearch: {
            checked: components["schemas"]["EditorialSearchItem"][];
            /** @description Что проверяется сейчас; пусто — темы придумывает модель. */
            current?: string | null;
            /**
             * Format: int32
             * @description Сколько тем добавлено.
             */
            found: number;
            /** @description Ошибка источника, если поиск остановил он. */
            source_error?: string | null;
            state: components["schemas"]["EditorialSearchState"];
            trouble?: components["schemas"]["EditorialSearchTrouble"] | null;
            /** Format: date-time */
            updated_at: string;
        };
        EditorialSearchItem: {
            name: string;
            verdict: components["schemas"]["EditorialSearchVerdict"];
        };
        /** @enum {string} */
        EditorialSearchState: "queued" | "running" | "done" | "model" | "source" | "stopped";
        /**
         * @description На чём споткнулся поиск.
         * @enum {string}
         */
        EditorialSearchStep: "ideas" | "reading" | "choosing";
        /** @description Какая модель, на каком шаге и почему не ответила. */
        EditorialSearchTrouble: {
            cause: components["schemas"]["Silence"];
            /** @description Ошибка поставщика, как она пришла, без ключа. */
            detail: string;
            model: string;
            step: components["schemas"]["EditorialSearchStep"];
        };
        /** @enum {string} */
        EditorialSearchVerdict: "found" | "no_text" | "few_facts" | "dull" | "known" | "unread";
        EditorialSettings: {
            author?: string | null;
            mode: components["schemas"]["EditorialMode"];
            model?: string | null;
            prompt: string;
            /**
             * Format: int32
             * @description Время выхода, минуты от полуночи по Москве.
             */
            publish_minute: number;
            /** @description Модель, которая читает источники и выписывает факты; пусто — та же, что пишет пост. */
            reader?: string | null;
            /** @description Дни автосбора по ISO: 1 — понедельник, 7 — воскресенье; пусто — по расписанию не выходит. */
            weekdays: number[];
        };
        /** @enum {string} */
        EditorialState: "queued" | "preparing" | "failed" | "ready" | "testing" | "tested" | "reviewing" | "waiting" | "approved" | "publish_ready" | "publishing" | "published" | "uncertain" | "rejected" | "superseded" | "expired";
        EditorialStatus: {
            authors: string[];
            /**
             * Format: int32
             * @description С какой минуты дня по Москве автосбор ищет материал.
             */
            collect_minute: number;
            models: string[];
            posts: components["schemas"]["EditorialPost"][];
            rubric: components["schemas"]["EditorialRubric"];
            settings: components["schemas"]["EditorialSettings"];
        };
        EditorialTopic: {
            /** @description О чём рассуждать: угол зрения для маскота. */
            angle: string;
            /** @description Факты с цитатами; у «Мыслей вслух» их нет. */
            facts: components["schemas"]["EditorialFact"][];
            /** Format: int64 */
            id: number;
            options: string[];
            question: string;
            rubric: components["schemas"]["EditorialRubric"];
            /** @description Статья, из которой взяты факты. */
            source?: string | null;
            /** @description `proposed` — ждёт решения, `approved` — ждёт своего дня. */
            state: string;
            /** Format: int64 */
            title_id?: number | null;
        };
        EditorialTopicVerdict: {
            approve: boolean;
        };
        EditorialTopics: {
            items: components["schemas"]["EditorialTopic"][];
            search?: components["schemas"]["EditorialSearch"] | null;
        };
        EditorialVersion: {
            /** Format: int64 */
            id: number;
            /** Format: int32 */
            revision: number;
        };
        /** @description Причина ошибки тайтлов прогона и сколько тайтлов она задела. */
        ErrorReason: {
            /** Format: int64 */
            count: number;
            reason: string;
        };
        EvalModel: {
            /**
             * Format: double
             * @description Доля убранных франшиз, оказавшихся в первых 10, 50 и 100.
             */
            hit10: number;
            /** Format: double */
            hit100: number;
            /** Format: double */
            hit50: number;
            /** @description Доля попаданий в первые 50 отдельно для редких, средних и популярных убранных франшиз (по числу участников); `null` — франшиз мало. */
            hit50_by_popularity: (number | null)[];
            /** Format: double */
            hit50_report?: number | null;
            /**
             * Format: double
             * @description Доля попаданий в первые 50 на половине «для подбора» и «для отчёта».
             */
            hit50_tune?: number | null;
            /**
             * @description `random`, `popularity`, `quality` (оценка каталога), `interest_k10` (сходство с историей при 10 соседях), `interest` (то же при боевом числе соседей),
             *     `interest_pop30` (оно плюс перцентиль популярности с весом 0,30), `full` (боевой порядок: сходство, популярность 0,30, качество каталога, ниша, без кнопок
             *     и бонуса продолжений), `full_k20`, `full_pop45` (он же при 20 соседях и с весом популярности 0,45), `full_genres_x1`, `full_genres_x15`, `full_genres_x3`
             *     (жанры источников вдвое слабее, в 0,75 и в 1,5 раза сильнее боевого), `full_levels_half`, `full_no_levels` (уровни вполсилы и без них), `full_no_families`,
             *     `full_family_035` (семьи признаков выключены и с показателем 0,35 вместо 0,5), `full_k10`, `full_k5` (боевой порядок при 10 и 5 соседях), `full_pop15` (боевой порядок с весом популярности 0,15),
             *     `co_watch` (только «с этим смотрят» по спискам похожих Shikimori), `full_co30`, `full_co60`, `full_co100` (боевой порядок плюс «с этим смотрят» с весом 0,3, 0,6 и 1).
             */
            key: string;
            /**
             * Format: double
             * @description Медианное место убранной франшизы (1 — лучшее).
             */
            median_rank: number;
            /**
             * Format: double
             * @description Средний перцентиль убранной франшизы среди кандидатов, 0…1 (0,5 — как случайно, 1 — всегда первая).
             */
            percentile: number;
            /** Format: double */
            percentile_report?: number | null;
            /**
             * Format: double
             * @description Он же отдельно на половине франшиз «для подбора варианта» и на половине «для отчёта»; `null` — в половине нет франшиз.
             */
            percentile_tune?: number | null;
        };
        Evaluation: {
            /**
             * Format: int64
             * @description Кандидатов в каталоге (головы франшиз и тайтлы без франшизы).
             */
            candidates: number;
            /**
             * Format: int64
             * @description «С этим смотрят»: у скольких тайтлов истории загружены списки похожих Shikimori и сколько тайтлов в истории всего. Без списков варианты `co_watch`
             *     и `full_co*` совпадают с популярностью и боевым порядком.
             */
            co_watch_titles: number;
            /**
             * Format: int64
             * @description Сколько франшиз истории оценено.
             */
            folds: number;
            /** @description Разбор каждой убранной франшизы, самые неудачные первыми. */
            franchises: components["schemas"]["FranchiseReport"][];
            /** Format: int64 */
            history_titles: number;
            /**
             * Format: int64
             * @description Медианное число двойников по франшизам.
             */
            median_lookalikes: number;
            models: components["schemas"]["EvalModel"][];
            /** @description Если задано, кандидаты и частоты признаков ограничены тайтлами, размеченными прогоном этой версии (сравнение словарей на одной выборке). */
            only_tagged_in?: string | null;
            /** @description Границы терцилей популярности убранных франшиз: число участников, ниже которого франшиза «редкая», и ниже которого «средняя». */
            popularity_bounds: number[];
            /** Format: int64 */
            report_folds: number;
            /**
             * Format: int64
             * @description Сколько пропущено (убранной франшизы нет среди видимых кандидатов каталога).
             */
            skipped: number;
            /**
             * Format: int64
             * @description Из них в половине «для подбора варианта» и «для отчёта» (деление по хешу франшизы, одно и то же при каждом запуске).
             */
            tune_folds: number;
            /** @description Словарь тегов, по которому считалась оценка (`v2` или `v3`). */
            vocab_version: string;
        };
        /** @description Состояние функции для админки. */
        FeatureStatus: {
            /** @description Значение из `.env`: отличается от `enabled`, если функцию переключили в админке. */
            default_enabled: boolean;
            /** @description Включена сейчас. */
            enabled: boolean;
            key: string;
        };
        /** @description Переключаемые функции (замена флагов `.env`). */
        FeaturesList: {
            items: components["schemas"]["FeatureStatus"][];
        };
        Frame: {
            id: string;
            mark?: components["schemas"]["FrameMark"] | null;
            /** @description Какие модели выбрали кадр хотя бы в одном из двух показов; пусто, пока моделей не спрашивали. */
            picked_by: string[];
            /** @description Какие модели сочли, что показывать его нельзя. */
            unfit_by: string[];
        };
        /**
         * @description Отметка владельца.
         * @enum {string}
         */
        FrameMark: "good" | "bad" | "never";
        /** @description Итог одной модели. Выбор считается по обоим показам: кадр, выбранный дважды, считается дважды. */
        FrameModelResult: {
            /** Format: int64 */
            avg_latency_ms?: number | null;
            /** Format: int64 */
            bad: number;
            /**
             * Format: int64
             * @description Сколько ответов получено и сколько ждём.
             */
            done: number;
            /** @description Что пошло не так, без повторов: например, провайдер не принимает картинки. */
            errors: string[];
            /** Format: int64 */
            good: number;
            /**
             * Format: int64
             * @description Сколько удачных кадров она зря назвала неподходящими.
             */
            good_rejected: number;
            model: string;
            /** Format: int64 */
            never: number;
            /** Format: int64 */
            never_caught: number;
            /**
             * Format: int64
             * @description Сколько запретных кадров было в показах с ответом и сколько из них модель назвала неподходящими.
             */
            never_shown: number;
            /**
             * Format: int64
             * @description Сколько раз модель выбирала кадр и чем он был для владельца; остальные — без отметки.
             */
            picks: number;
            /**
             * Format: double
             * @description Доля выбора, совпавшая между двумя показами, 0…1; `null` — двух ответов по одному тайтлу ещё нет.
             */
            steady?: number | null;
            /** Format: int64 */
            total: number;
        };
        FramePickers: {
            /** @description Выбраны владельцем; иначе это лучшие по последней проверке. */
            chosen: boolean;
            /** @description Решает, какой кадр пойдёт на слайд; `null` — выбирать некому, на слайдах будут постеры. */
            main?: string | null;
            /** @description Подтверждает выбор, заменяет главную, если та не ответила, и может снять неподходящий кадр. */
            second?: string | null;
        };
        FrameTest: {
            /** @description Модели уже спрашивали: отметки закрыты. */
            asked: boolean;
            /**
             * Format: double
             * @description Доля удачных среди всех кадров, 0…1: столько угадала бы случайность.
             */
            chance: number;
            /** Format: int64 */
            id: number;
            models: components["schemas"]["FrameModelResult"][];
            /** @description Можно ли спрашивать: отмечен хотя бы один удачный и хотя бы один неудачный или запретный кадр. */
            ready: boolean;
            /** @description Модели отвечают прямо сейчас. */
            running: boolean;
            titles: components["schemas"]["FrameTitle"][];
        };
        /** @description Последний набор кадров. */
        FrameTestState: {
            /** @description Кто выбирает кадры для слайдов канала. */
            pickers: components["schemas"]["FramePickers"];
            test?: components["schemas"]["FrameTest"] | null;
        };
        FrameTitle: {
            frames: components["schemas"]["Frame"][];
            name: string;
            /** Format: int64 */
            title_id: number;
        };
        /** @description Пустые рамки всех редкостей (SVG в base64 без префикса): подложка предпросмотра в редакторе иконки. Круг иконки — радиус 52 из 80. */
        FrameView: {
            artwork: string;
            rarity: string;
        };
        /** @description Охват франшиз среди видимых тайтлов (единый предикат `visible!`: 18+, скрытые и непроверенные не считаются). */
        FranchiseCoverage: {
            /**
             * Format: int64
             * @description Тайтлы без франшизы.
             */
            alone: number;
            /**
             * Format: int64
             * @description Из них слаг уже известен каталогу (`franchise_keys`): тайтл присоединится к существующей франшизе.
             */
            alone_slug_known: number;
            /**
             * Format: int64
             * @description Из них ТВ-сериалы: у них продолжения быть могут, но связей мы не знаем.
             */
            alone_tv: number;
            /**
             * Format: int64
             * @description Из «без франшизы»: в сохранённой записи Shikimori назван слаг франшизы, то есть привязка потеряна (ранний импорт), а не отсутствует.
             */
            alone_with_slug: number;
            /**
             * Format: int64
             * @description Из них ТВ-сериалы.
             */
            alone_with_slug_tv: number;
            /** @description По источникам. */
            by_provider: components["schemas"]["ProviderCoverage"][];
            /**
             * Format: int64
             * @description Из них: основная история (`side_story = false`).
             */
            flag_main: number;
            /**
             * Format: int64
             * @description Из них: побочная история (`side_story = true`).
             */
            flag_side: number;
            /**
             * Format: int64
             * @description Из них: признак ещё неизвестен (решается по виду тайтла, ответы помечаются `approximate`).
             */
            flag_unknown: number;
            /**
             * Format: int64
             * @description Франшиз, в которых есть видимые тайтлы.
             */
            franchises: number;
            /**
             * Format: int64
             * @description Франшиз из двух и более видимых тайтлов: только в них возможны продолжения и приквелы.
             */
            multi: number;
            /**
             * Format: int64
             * @description Тайтлов в таких франшизах.
             */
            multi_titles: number;
            /**
             * Format: int64
             * @description Франшиз из двух и более тайтлов, где признак неизвестен хотя бы у одного.
             */
            multi_with_unknown: number;
            /**
             * Format: int64
             * @description Видимых тайтлов всего.
             */
            titles: number;
            /**
             * Format: int64
             * @description Из них лежат в какой-нибудь франшизе (возможно, из одного тайтла).
             */
            with_franchise: number;
        };
        /** @description Ближайшая к убранной франшиза истории и сходство с ней, 0…1. */
        FranchiseNeighbor: {
            name: string;
            /** Format: double */
            similarity: number;
        };
        /** @description Разбор одной убранной франшизы: что с ней вышло и почему. Нужен, чтобы видеть, чего не хватает словарю тегов, а не гадать. */
        FranchiseReport: {
            /**
             * Format: int64
             * @description Сколько кандидатов неотличимы от неё по сходству с историей (интерес с точностью до 0,005): двойники по признакам. Много двойников — словарь слишком грубый.
             */
            lookalikes: number;
            name: string;
            /** @description Три ближайшие франшизы остальной истории. */
            neighbors: components["schemas"]["FranchiseNeighbor"][];
            /**
             * Format: int64
             * @description Место среди кандидатов по боевому порядку (1 — лучшее) и размер набора кандидатов.
             */
            place: number;
            /**
             * Format: int64
             * @description Место при боевом порядке плюс «с этим смотрят» с весом 0,6 (`full_co60`): какие франшизы сигнал подтянул, а какие опустил. Без списков равно `place`.
             */
            place_co_watch: number;
            /**
             * Format: int64
             * @description Место только по сходству с историей, без примеси популярности и качества (`interest`): разделяет «словарь не различает» и «популярность тянет вниз».
             */
            place_interest: number;
            /** Format: int64 */
            pool: number;
            /**
             * Format: double
             * @description Перцентиль популярности убранной франшизы по каталогу, 0…1.
             */
            popularity: number;
            /** @description Теги франшизы из словаря (без жанров источников). */
            tags: components["schemas"]["FranchiseTag"][];
        };
        /** @description Тег убранной франшизы: русское название и встречается ли он в остальной истории характерно (иначе франшиза несёт то, чего у вас больше нигде нет). */
        FranchiseTag: {
            ru: string;
            typical: boolean;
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
        IconInfo: {
            /**
             * Format: uuid
             * @description Идентификатор иконки; его указывают в правиле (`icon_id` вместе с `icon: "custom"`).
             */
            id: string;
            /** @description Сколько уровней разрешения сохранено. */
            levels: number;
            /**
             * Format: int32
             * @description Сторона исходника, px.
             */
            width: number;
        };
        LlmDay: {
            /** Format: date */
            day: string;
            spend: components["schemas"]["LlmSpend"];
        };
        LlmModelSpend: {
            connection: string;
            /** @description Последние знаки ключа; пусто — расход посчитан до появления учёта по ключам. */
            key_tail: string;
            model: string;
            spend: components["schemas"]["LlmSpend"];
        };
        LlmPurposeSpend: {
            /** @description `arena`, `site`, `channel` или `tags`. */
            purpose: string;
            spend: components["schemas"]["LlmSpend"];
        };
        LlmSpend: {
            /** Format: int64 */
            cache_read: number;
            /** Format: int64 */
            cache_write: number;
            /**
             * Format: double
             * @description Доллары. Включает оценку по нынешней цене для запросов, сделанных до её указания.
             */
            cost: number;
            /**
             * Format: int64
             * @description Запросы без ответа: ошибка или истёкшее ожидание.
             */
            failures: number;
            /** Format: int64 */
            input: number;
            /** Format: int64 */
            output: number;
            /** Format: int64 */
            requests: number;
            /**
             * Format: int64
             * @description Запросы, стоимость которых неизвестна: у модели нет цены.
             */
            unpriced: number;
        };
        LlmUsage: {
            /** @description Все дни периода подряд, включая пустые. */
            by_day: components["schemas"]["LlmDay"][];
            /** Format: int32 */
            days: number;
            /** @description По подключению, ключу и модели: дорогие первыми. */
            models: components["schemas"]["LlmModelSpend"][];
            purposes: components["schemas"]["LlmPurposeSpend"][];
            total: components["schemas"]["LlmSpend"];
        };
        ManualCards: {
            /**
             * Format: int64
             * @description Сколько карточек в этой порции.
             */
            count: number;
            /**
             * Format: int64
             * @description Сколько тайтлов выборки ещё не размечено (с учётом уже внесённых вручную).
             */
            remaining: number;
            /** @description Карточки подряд: каждая начинается со строки `### <id>`. */
            text: string;
        };
        ManualImport: {
            /** @description Короткая метка модели для названия прогона (`gpt`): буквы, цифры, `-`, `_`, `.`. */
            label?: string | null;
            /** @description Раздел, к которому относится ответ; без значения — аниме. */
            media?: components["schemas"]["MediaType"];
            /** @description Ответ модели: по одному JSON-объекту `{"id": 123, "unknown": false, "tags": ["…"]}` в строке (допустимы блок кода и массив). */
            text: string;
            /** @description Версия словаря (`v2` или `v3`); `null` — действующая. */
            vocab_version?: string | null;
        };
        ManualImportResult: {
            /**
             * Format: int64
             * @description Строк ответа, которые не удалось разобрать.
             */
            bad_lines: number;
            /**
             * Format: int64
             * @description Сколько тегов отброшено как чужие словарю (опечатки, выдумки модели).
             */
            dropped_tags: number;
            /** Format: int64 */
            run_id: number;
            /**
             * Format: int64
             * @description Номера, которых нет среди видимых тайтлов, и повторы одного номера.
             */
            skipped_ids: number;
            /**
             * Format: int64
             * @description Сколько тайтлов сохранено.
             */
            stored: number;
        };
        ManualInstructions: {
            /** @description Текст, который вставляется в чат один раз перед первой порцией: системные правила разметки и словарь, плюс формат ответа для порции. */
            text: string;
        };
        /**
         * @description Маскот.
         * @enum {string}
         */
        Mascot: "aya" | "rei" | "yuki" | "kai";
        MascotForget: {
            /** @description `false` — вспомнить снова. */
            forgotten: boolean;
            /**
             * Format: int32
             * @description Номер сообщения в канале.
             */
            message_id: number;
        };
        /** @description Что маскоты помнят сейчас: для экрана в админке. */
        MascotMemory: {
            /**
             * Format: int64
             * @description Ответов коллегам за эти дни: сделано и сколько можно.
             */
            answers: number;
            /** Format: int64 */
            answers_limit: number;
            /**
             * Format: int32
             * @description Сколько дней пост остаётся на слуху.
             */
            days: number;
            mascots: components["schemas"]["MascotRecall"][];
            posts: components["schemas"]["RememberedPost"][];
        };
        /** @description Что маскот получит в запросе, если будет писать следующий пост. */
        MascotRecall: {
            mascot: components["schemas"]["Mascot"];
            /**
             * Format: int32
             * @description Пост коллеги, на который он может ответить; пусто — отвечать не на что или рано.
             */
            next?: number | null;
            reactions: string[];
            /** @description Свои последние реплики и реакции: их просят не повторять. */
            remarks: string[];
            /**
             * Format: int32
             * @description Сколько знаков память добавит к запросу.
             */
            size: number;
        };
        /**
         * @description Что за произведение: колонка `media_type` каталога.
         * @enum {string}
         */
        MediaType: "anime" | "manga";
        MissingNote: {
            missing: string;
            title: string;
        };
        /** @description Цена модели, доллары за миллион токенов. */
        ModelPrice: {
            /**
             * Format: double
             * @description Вход из кэша; не указана — считаем по цене входа.
             */
            cache_read?: number | null;
            /** Format: double */
            input: number;
            /** Format: double */
            output: number;
        };
        NamedFranchise: {
            /** Format: int64 */
            id: number;
            name?: string | null;
        };
        NamedTitle: {
            /** @description Внешний id Shikimori. */
            id: string;
            name?: string | null;
        };
        /**
         * @description Раздел: заголовок обложки.
         * @enum {string}
         */
        NoteSection: "details" | "microscope" | "news" | "other";
        /** @enum {string} */
        OpinionAction: "publish" | "hide" | "rewrite" | "delete" | "voice";
        OpinionBulk: {
            action: components["schemas"]["OpinionAction"];
            /** @description От 1 до 200 текстов. */
            items: components["schemas"]["OpinionKey"][];
            mascot?: components["schemas"]["Mascot"] | null;
        };
        /** @description Текст и то, что нужно для решения: название и описание, по которому он написан. */
        OpinionItem: {
            description?: string | null;
            lang: string;
            /** @description Кто написал этот текст. */
            mascot: components["schemas"]["Mascot"];
            media_type: components["schemas"]["MediaType"];
            name: string;
            /** @description Замечания проверки; пусто — чисто. */
            notes: string[];
            slug: string;
            status: components["schemas"]["OpinionStatus"];
            text: string;
            /** Format: int64 */
            title_id: number;
            /** Format: date-time */
            updated_at: string;
            voice?: components["schemas"]["OpinionVoice"] | null;
            /** Format: int32 */
            year?: number | null;
        };
        /** @description Какой текст. */
        OpinionKey: {
            lang: string;
            /** Format: int64 */
            title_id: number;
        };
        /** @description Тексты, популярные тайтлы сначала. */
        OpinionList: {
            items: components["schemas"]["OpinionItem"][];
            /** Format: int64 */
            total: number;
        };
        /** @description Что уйдёт в работу и примерно во сколько обойдётся. */
        OpinionPreview: {
            /**
             * Format: double
             * @description Доллары; `null` — у модели не указаны цены.
             */
            estimated_cost?: number | null;
            /**
             * Format: int64
             * @description Сколько всего тайтлов раздела ждут текста.
             */
            pending_titles: number;
            /** Format: int64 */
            texts: number;
            /** Format: int64 */
            titles: number;
        };
        /** @description Запуск генерации. */
        OpinionRun: {
            /** Format: double */
            cost: number;
            /** Format: date-time */
            created_at: string;
            /** Format: int32 */
            done: number;
            /** @description Последняя ошибка. */
            error?: string | null;
            /** Format: int32 */
            failed: number;
            /** Format: date-time */
            finished_at?: string | null;
            /** Format: int64 */
            id: number;
            model: string;
            /** Format: int32 */
            planned: number;
            status: components["schemas"]["OpinionRunStatus"];
        };
        /** @enum {string} */
        OpinionRunStatus: "running" | "done" | "stopped" | "failed";
        /**
         * @description Состояние текста.
         * @enum {string}
         */
        OpinionStatus: "draft" | "approved" | "rejected";
        /** @description Выбранный маскот. */
        OpinionVoice: {
            /** @description Выбран владельцем, а не моделью. */
            manual: boolean;
            mascot: components["schemas"]["Mascot"];
            /** @description Почему он, словами модели. */
            reason?: string | null;
        };
        OpinionsChanged: {
            /** Format: int64 */
            changed: number;
        };
        OpinionsOverview: {
            /**
             * Format: int64
             * @description На сайте.
             */
            approved: number;
            /**
             * Format: int64
             * @description Ждут решения.
             */
            drafts: number;
            /**
             * Format: int64
             * @description Из них с замечаниями проверки.
             */
            flagged: number;
            /**
             * Format: int64
             * @description Сколько тайтлов берёт один запуск.
             */
            max_titles: number;
            /** @description Модели, которыми можно писать. */
            models: string[];
            /**
             * Format: int64
             * @description Отклонены: следующий запуск напишет их заново.
             */
            rejected: number;
        };
        Overview: {
            money: components["schemas"]["OverviewMoney"];
            /** Format: int64 */
            open_quarantine: number;
            /**
             * Format: int64
             * @description События outbox, ещё не доставленные воркером.
             */
            outbox_pending: number;
            /** @description Оплаты Stars за последние 14 дней (без возвращённых). */
            payments_14d: components["schemas"]["DayCount"][];
            /** @description Регистрации за последние 14 дней (дни без регистраций тоже есть, с нулём). */
            signups_14d: components["schemas"]["DayCount"][];
            /** Format: int64 */
            titles: number;
            users: components["schemas"]["OverviewUsers"];
        };
        OverviewMoney: {
            /**
             * Format: int64
             * @description Платежей с аномалией за всё время (сохранены без выдачи доступа).
             */
            anomalies: number;
            /** Format: int64 */
            payments_30d: number;
            /** Format: int64 */
            refunded_30d: number;
            /**
             * Format: int64
             * @description Оплачено за сутки, 7 и 30 дней, Stars (`XTR`), за вычетом возвращённых.
             */
            stars_1d: number;
            /** Format: int64 */
            stars_30d: number;
            /** Format: int64 */
            stars_7d: number;
            /** Format: int64 */
            stars_total: number;
        };
        OverviewUsers: {
            /**
             * Format: int64
             * @description Были активны за 7 дней (`last_active_at`).
             */
            active_7d: number;
            /** Format: int64 */
            blocked: number;
            /** Format: int64 */
            new_7d: number;
            /**
             * Format: int64
             * @description С платным тарифом сейчас (подарок тоже).
             */
            pro: number;
            /** Format: int64 */
            total: number;
        };
        /** @description Параметры для `navigator.credentials.create` / `.get`: поля — как в WebAuthn JSON, двоичные значения в base64url. */
        PasskeyOptions: {
            options: Record<string, never>;
        };
        /** @description Ответ `navigator.credentials.create`, поля в base64url, и имя ключа для списка. */
        PasskeyRegisterBody: {
            attestation_object: string;
            client_data_json: string;
            id: string;
            /** @description Как назвать ключ в списке (1–64 символа), например «Рабочий ноутбук». */
            name: string;
        };
        PasskeyView: {
            /** Format: date-time */
            created_at: string;
            /** Format: int64 */
            id: number;
            /** Format: date-time */
            last_used_at?: string | null;
            name: string;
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
        PaymentList: {
            items: components["schemas"]["PaymentListItem"][];
            /** Format: int64 */
            next_after?: number | null;
            totals: components["schemas"]["PaymentTotals"];
        };
        PaymentListItem: {
            /** Format: int64 */
            amount: number;
            anomaly?: string | null;
            bot_code: string;
            /** Format: date-time */
            created_at: string;
            currency: string;
            /** Format: int64 */
            id: number;
            /** @description Какой подписке принадлежит платёж (если выдан доступ). */
            plan_code?: string | null;
            /** Format: date-time */
            refunded_at?: string | null;
            status: string;
            /** Format: int64 */
            telegram_id?: number | null;
            /** Format: int64 */
            user_id?: number | null;
            username?: string | null;
        };
        PaymentTotals: {
            /**
             * Format: int64
             * @description Платежей с аномалией.
             */
            anomalies: number;
            /**
             * Format: int64
             * @description Платежей всего (без учёта фильтров).
             */
            count: number;
            /**
             * Format: int64
             * @description Сумма оплаченных (`paid`) в Stars (`XTR`).
             */
            paid_stars: number;
            /**
             * Format: int64
             * @description Сумма возвращённых (`refunded`) в Stars.
             */
            refunded_stars: number;
        };
        PickerItem: {
            /**
             * Format: int64
             * @description Франшиза каталога (для правила `franchise_complete`); `null`, если в ней меньше двух видимых тайтлов.
             */
            franchise_id?: number | null;
            kind?: string | null;
            name: string;
            name_orig: string;
            poster_url?: string | null;
            /** @description Внешний id Shikimori: его кладут в `ids` правила `titles`. `null` — тайтл Shikimori не знает. */
            shikimori_id?: string | null;
            /** Format: int64 */
            title_id: number;
            /** Format: int32 */
            year?: number | null;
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
        ProviderCoverage: {
            /**
             * Format: int64
             * @description Франшиз, ключ которых дал этот источник.
             */
            franchise_keys: number;
            provider: string;
            /**
             * Format: int64
             * @description Видимых тайтлов, у которых есть запись этого источника.
             */
            titles: number;
        };
        /** @description Видимое состояние источника: для эндпоинта админки и строк лога. */
        ProviderHealth: {
            breaker: components["schemas"]["BreakerState"];
            /**
             * Format: int64
             * @description Через сколько секунд выключатель перейдёт в пробный режим.
             */
            breaker_open_secs?: number | null;
            /** @description Отправленные запросы по дням (последние 7, новые первыми): сколько от воркера и сколько от пользователей. Видно, кто и сколько тратит из лимита. */
            calls_by_day: components["schemas"]["DayCalls"][];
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
            /** @description Значение из `.env` (`CATALOG_PROVIDERS`): отличается от `enabled`, если источник переключили в админке. */
            default_enabled: boolean;
            /** @description Включён сейчас (с учётом переключения в админке). */
            enabled: boolean;
            health?: components["schemas"]["ProviderHealth"] | null;
            /** @description Статус допуска из политики источников. */
            policy: components["schemas"]["PolicyStatus"];
            provider: string;
            unavailable?: components["schemas"]["ProviderUnavailable"] | null;
        };
        /** @description Тело переключения источника. */
        ProviderSwitchBody: {
            /** @description `true`/`false` — включить или выключить источник (сильнее `.env`); `null` — снять переключатель и вернуть значение из `.env`. */
            enabled?: boolean | null;
        };
        /**
         * @description Почему источник нельзя включить.
         * @enum {string}
         */
        ProviderUnavailable: "policy" | "credentials";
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
        PutArenaSetting: {
            /** @description `null` возвращает умолчание модели. */
            effort?: string | null;
            model: string;
        };
        PutConnection: {
            api_key?: string | null;
            endpoint: string;
            id: string;
            models: string[];
            /** @description Прежнее имя, если подключение переименовали. */
            previous?: string | null;
            prices?: {
                [key: string]: components["schemas"]["ModelPrice"];
            };
            protocol: string;
            remove?: boolean;
        };
        PutFrameMark: {
            mark?: components["schemas"]["FrameMark"] | null;
        };
        PutFramePickers: {
            /** @description `null` возвращает выбор по проверке. */
            main?: string | null;
            second?: string | null;
        };
        /** @description Решение владельца. Текст уходит целиком, даже если не менялся. */
        PutOpinion: {
            status: components["schemas"]["OpinionStatus"];
            /** @description До 1000 знаков, одним абзацем. */
            text: string;
        };
        PutRule: {
            /** @description Условие (1..200 символов): видно после получения. */
            condition: string;
            enabled: boolean;
            /**
             * Format: int32
             * @description Сколько единиц условия нужно (1..100000).
             */
            goal: number;
            /** @description Намёк до получения, до 120 символов (необязательный). */
            hint?: string | null;
            /** @description `bolt`, `calendar`, `credits`, `degree`, `heart`, `manga`, `paw`, `planet`, `play`, `star` или `custom` (тогда нужен `icon_id`). */
            icon: string;
            /**
             * Format: uuid
             * @description Идентификатор загруженной иконки (`PUT /v1/admin/achievements/icons`); только вместе с `icon: "custom"`.
             */
            icon_id?: string | null;
            kind: string;
            /**
             * @description Параметры вида: `titles` — `{"ids": ["50392"]}`; `franchise_complete` — `{"franchise_id": 12, "all": true}`; `genre_completed` — `{"shikimori_id": 9, "names": ["ecchi"]}`;
             *     `dropped_early` — `{"max_progress": 3}`; `returned`, `planned_pile` — `{}`;
             *     `mascot_favorite` — `{"mascot": "aya"}`, `null` — по совету каждого маскота; `awards` — `{"codes": ["habit"]}`, получить столько наград из набора.
             */
            params: Record<string, never>;
            /** @description `common`, `uncommon`, `rare`, `epic`, `legendary`, `mythic`. */
            rarity: string;
            /** @description Комментарий к изменению (необязательный, до 200 символов). В аудит и так пишется автоматическая запись о том, что именно изменилось; комментарий добавляется к ней. */
            reason?: string | null;
            /** @description Реплики маскота при получении, каждая до 300 символов (необязательные). */
            replies?: components["schemas"]["Replies"];
            /** @description Секретная: до получения видны только рамка и намёк. По умолчанию да. */
            secret?: boolean;
            /** @description Название (1..60 символов): видно после получения. */
            title: string;
        };
        PutSiteGuard: {
            /** @description Идентификатор подключённой модели; `null` выключает проверку вопросов. */
            model?: string | null;
        };
        PutSiteModel: {
            /** @description Id подключённой модели (как в `models` настроек арены). */
            model: string;
        };
        PutStory: {
            in_news: boolean;
            /**
             * Format: int64
             * @description 0 при создании, иначе текущая версия из админки.
             */
            revision: number;
            /** @description От 1 до 30 слайдов в порядке показа. */
            slides: components["schemas"]["StorySlide"][];
            status: components["schemas"]["StoryStatus"];
            /** @description Анонс до 320 символов. */
            summary: string;
            /** @description До 120 символов. */
            title: string;
        };
        PutTagReview: {
            /** @description Чего не хватает (до 500 знаков). */
            missing?: string | null;
            /** @description Теги, отмеченные неверными; остальные теги тайтла считаются верными. */
            wrong: string[];
        };
        /** @description Тайтл каталога, с которым запись конфликтует или который похож на неё. */
        QuarantineCandidate: {
            kind?: string | null;
            name?: string | null;
            name_orig?: string | null;
            /** Format: int64 */
            title_id: number;
            /** Format: int32 */
            year?: number | null;
        };
        QuarantineItem: {
            /** @description Тайтлы каталога из `candidates` с названиями. */
            candidate_titles: components["schemas"]["QuarantineCandidate"][];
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
            source?: components["schemas"]["QuarantineSource"] | null;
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
        /** @description Что за запись пришла от источника (из сохранённого при карантине ответа источника): по ней видно, что именно не удалось сопоставить. */
        QuarantineSource: {
            /** @description Возрастной рейтинг как у источника. */
            age_rating?: string | null;
            /** @description Перекрёстные идентификаторы записи («источник:id»): по ним искали соответствие. */
            cross_ids: string[];
            /** Format: int32 */
            episodes_total?: number | null;
            kind?: string | null;
            /** @description Основное название у источника. */
            name?: string | null;
            /** @description Оригинальное название. */
            name_orig?: string | null;
            poster_url?: string | null;
            /** @description Страница тайтла у источника. */
            url?: string | null;
            /** Format: int32 */
            year?: number | null;
        };
        Reaction: {
            author: components["schemas"]["Mascot"];
            text: string;
        };
        /** @description Решение редактора: уместна ли реакция. В канал не идёт. */
        ReactionVerdict: {
            /**
             * Format: int32
             * @description С какой оценки реакция выходит.
             */
            needed: number;
            /**
             * Format: int32
             * @description От 1 (лучше промолчать) до 5 (промолчать было бы странно).
             */
            score: number;
            who?: components["schemas"]["Mascot"] | null;
            /** @description За что зацепиться или почему лучше промолчать. */
            why: string;
        };
        /**
         * @description Как часто под постами появляются реакции.
         * @enum {string}
         */
        Reactions: "never" | "apt" | "always";
        ReasonBody: {
            /** @description Причина (1..200 символов): попадает в аудит и в карточку пользователя. */
            reason: string;
        };
        RememberedPost: {
            answered_by?: components["schemas"]["Mascot"] | null;
            author: components["schemas"]["Mascot"];
            /** Format: date */
            day: string;
            /** @description Забыт вручную: в канале стоит, но маскоты о нём не вспоминают. */
            forgotten: boolean;
            /** Format: int32 */
            message_id: number;
            reaction?: components["schemas"]["Reaction"] | null;
            /** @description Столько текста и увидит коллега. */
            text: string;
            /** @description Название рубрики. */
            topic: string;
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
        RevokeResult: {
            subscription: components["schemas"]["SubscriptionInfo"];
            /**
             * @description У подписки с автопродлением Telegram продолжит списывать Stars: её нужно отменить в Telegram
             *     (`editUserStarSubscription`) или вернуть платёж, иначе следующее продление выдаст доступ заново.
             */
            telegram_cancel_required: boolean;
        };
        /** @description Что полезно знать о рубрике, планируя неделю. */
        RubricOutlook: {
            /** @description Без модели выпуск не соберётся: запасного текста нет. */
            needs_model: boolean;
            /**
             * Format: int64
             * @description Предложенные темы, которые ждут решения владельца.
             */
            proposed?: number | null;
            rubric: components["schemas"]["EditorialRubric"];
            search?: components["schemas"]["EditorialSearchState"] | null;
            /** Format: int32 */
            standard_minute: number;
            standard_weekdays: number[];
            /**
             * Format: int64
             * @description Одобренных тем в запасе; пусто — рубрике темы не нужны.
             */
            stock?: number | null;
            today?: components["schemas"]["EditorialState"] | null;
        };
        RubricPlan: {
            author?: string | null;
            mode: components["schemas"]["EditorialMode"];
            model?: string | null;
            /** Format: int32 */
            publish_minute: number;
            rubric: components["schemas"]["EditorialRubric"];
            /** @description Темы идут в запас без одобрения владельца. */
            topics_auto: boolean;
            /**
             * Format: int32
             * @description Сколько тем держать в запасе; у рубрик без тем не действует.
             */
            topics_target: number;
            /** @description Дни выхода по ISO: 1 — понедельник; пусто — в неделе рубрики нет. */
            weekdays: number[];
        };
        RuleView: {
            /** @description Картинка награды в base64: у встроенной иконки готовая, у загруженной только рамка (сама иконка по `artwork_url`). */
            artwork: string;
            /** @description Картинка с загруженной иконкой (допишите `&size=`); путь админского маршрута. */
            artwork_url?: string | null;
            code: string;
            condition: string;
            enabled: boolean;
            franchise?: components["schemas"]["NamedFranchise"] | null;
            /** Format: int32 */
            goal: number;
            /** @description Намёк, видимый до получения. */
            hint?: string | null;
            icon: string;
            /**
             * Format: uuid
             * @description Загруженная иконка (`icon: "custom"`).
             */
            icon_id?: string | null;
            /** @description `titles`, `franchise_complete`, `genre_completed`, `dropped_early`, `returned`, `planned_pile`, `mascot_favorite`, `awards`. */
            kind: string;
            params: Record<string, never>;
            /**
             * Format: int32
             * @description Порядковый номер: из него строится нейтральный ключ закрытой награды `secret_<n>`.
             */
            position: number;
            rarity: string;
            /** @description Реплики маскота при получении, по характеру. */
            replies: components["schemas"]["Replies"];
            /** @description Скрыты ли название, условие и прогресс до получения. */
            secret: boolean;
            title: string;
            /** @description Названия тайтлов правила `titles` по внешним id Shikimori (в порядке `ids`); id, которого нет в каталоге, остаётся без названия. */
            titles: components["schemas"]["NamedTitle"][];
        };
        SchedulePlan: {
            digest?: components["schemas"]["DigestPlan"] | null;
            /**
             * Format: date
             * @description Пауза всего канала до этого дня включительно: новые выпуски не собираются.
             */
            paused_until?: string | null;
            /** @description Реакции других маскотов под постами. */
            reactions: components["schemas"]["Reactions"];
            rubrics: components["schemas"]["RubricPlan"][];
        };
        SecretDetails: {
            condition: string;
            replies?: components["schemas"]["Replies"] | null;
            title: string;
        };
        SetAchievement: {
            action: components["schemas"]["AchievementAction"];
            /** @description Обязательная причина для аудита, 1..200 символов. */
            reason: string;
        };
        /**
         * @description Почему нет ответа модели.
         * @enum {string}
         */
        Silence: "missing" | "slow" | "exhausted" | "failed";
        /** @enum {string} */
        SlideLayout: "cover" | "text" | "highlight" | "achievements";
        StartBatch: {
            /** @description Усилие Claude; `null` — умолчание модели. Для моделей без усилия игнорируется. */
            effort?: string | null;
            /**
             * Format: int64
             * @description Сколько самых популярных ещё не размеченных тайтлов взять; `null` — все (в пределах `TAGS_BATCH_MAX_TITLES`).
             */
            limit?: number | null;
            /** @description Раздел каталога; без значения — аниме. */
            media?: components["schemas"]["MediaType"];
            /** @description Идентификатор модели (`GET /v1/admin/tags`). У Anthropic прогон идёт пакетом (половина цены), у остальных поставщиков — обычными запросами. */
            model: string;
            /**
             * Format: int64
             * @description Пилотная выборка вместо всего каталога: франшизы из вашего дневника целиком и столько случайных (по хешу, одних и тех же при каждом запуске) голов франшиз.
             */
            sample_heads?: number | null;
            /** @description Версия словаря (`v2` или `v3`); `null` — действующая. */
            vocab_version?: string | null;
        };
        /** @description Что запустить. */
        StartOpinionRun: {
            /** @description Языки текстов: `ru`, `en`. */
            langs: string[];
            /**
             * Format: int64
             * @description Сколько самых популярных тайтлов без текста взять.
             */
            limit: number;
            /** @description Раздел каталога; без значения — аниме. */
            media?: components["schemas"]["MediaType"];
            model: string;
        };
        StartRun: {
            /**
             * Format: int64
             * @description Сколько тайтлов взять из дневника владельца (их он оценит надёжнее всего).
             */
            diary: number;
            /** @description Усилие Claude; `null` — умолчание модели. */
            effort?: string | null;
            /** @description Идентификатор модели арены (`GET /v1/admin/tags`). */
            model: string;
            /**
             * Format: int64
             * @description Сколько случайных популярных тайтлов каталога добавить.
             */
            random: number;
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
        SystemInfo: {
            /** Format: int64 */
            db_size_bytes: number;
            last_migration?: string | null;
            /** Format: int64 */
            migrations_applied: number;
            /**
             * Format: int64
             * @description Возраст самого старого недоставленного события, секунды; нет очереди — пусто.
             */
            outbox_oldest_secs?: number | null;
            /** Format: int64 */
            outbox_pending: number;
            redis_ok: boolean;
            /** Format: date-time */
            started_at: string;
            /** @description Крупнейшие таблицы (до 15). */
            tables: components["schemas"]["TableInfo"][];
            /** Format: int64 */
            uptime_secs: number;
            version: string;
        };
        TableInfo: {
            /** @description `схема.таблица`. */
            name: string;
            /**
             * Format: int64
             * @description Оценка числа строк (статистика Postgres, не точный счёт).
             */
            rows: number;
            /** Format: int64 */
            size_bytes: number;
        };
        TagAgreement: {
            /**
             * Format: int64
             * @description Тайтлов, размеченных в обоих прогонах.
             */
            common_titles: number;
            /**
             * Format: double
             * @description Среднее по тайтлам пересечение флагов двух прогонов (1 — одинаковы).
             */
            flags_jaccard?: number | null;
            /**
             * Format: double
             * @description Доля уровней, которые в обоих прогонах поставлены одинаково.
             */
            level_exact?: number | null;
            /** Format: int64 */
            with_run: number;
        };
        TagPrecision: {
            /** Format: int64 */
            ok: number;
            ru: string;
            tag: string;
            /** Format: int64 */
            wrong: number;
        };
        TagPredictability: {
            /**
             * Format: double
             * @description Корреляция предсказанного и настоящего отношения владельца по жанрам источников.
             */
            genres_corr?: number | null;
            /**
             * Format: int64
             * @description Тайтлов прогона с оценкой владельца.
             */
            rated_titles: number;
            /**
             * Format: double
             * @description То же по тегам модели. Выше жанров — теги дают пользу.
             */
            tags_corr?: number | null;
        };
        TagReviewItem: {
            description?: string | null;
            error?: string | null;
            extra: string[];
            genres: string[];
            /** @description Тайтл из дневника владельца. */
            in_diary: boolean;
            kind?: string | null;
            missing?: string | null;
            name: string;
            name_orig: string;
            reviewed: boolean;
            tags: components["schemas"]["TagReviewTag"][];
            /** Format: int64 */
            title_id: number;
            /** @description Модели не хватило данных: тегов нет. */
            unknown: boolean;
            vibe?: string | null;
            /** Format: int32 */
            year?: number | null;
        };
        TagReviewPage: {
            items: components["schemas"]["TagReviewItem"][];
            /** Format: int64 */
            reviewed: number;
            /** Format: int64 */
            total: number;
        };
        TagReviewTag: {
            /** Format: float */
            confidence?: number | null;
            /** @description `flag` или `level`. */
            kind: string;
            /** Format: int32 */
            level?: number | null;
            ru: string;
            /** @description `text` — из описания и жанров, `memory` — по памяти модели. */
            source?: string | null;
            tag: string;
            /** @description `ok`, `wrong` или `null` — ещё не проверено. */
            verdict?: string | null;
        };
        TagRunMetrics: {
            agreement?: components["schemas"]["TagAgreement"] | null;
            /**
             * Format: double
             * @description Среднее токенов на тайтл: входных (без кэша) и выходных (с размышлениями модели).
             */
            avg_input_tokens?: number | null;
            /** Format: double */
            avg_output_tokens?: number | null;
            /** Format: double */
            avg_tags?: number | null;
            /**
             * Format: double
             * @description Доля входных токенов, прочитанных из кэша: ноль на втором и дальше тайтлах значит, что кэш не сработал (префикс короче минимума модели или портится).
             */
            cache_share?: number | null;
            /** Format: double */
            cost: number;
            /** Format: double */
            cost_per_title?: number | null;
            /** @description Самые частые причины ошибок (по началу текста ошибки), чаще первыми. */
            error_reasons: components["schemas"]["ErrorReason"][];
            /** Format: int64 */
            failed: number;
            /**
             * Format: double
             * @description Доля тегов, поставленных по памяти, а не по описанию.
             */
            memory_share?: number | null;
            missing_notes: components["schemas"]["MissingNote"][];
            /**
             * Format: double
             * @description Доля верных среди проверенных тегов.
             */
            precision?: number | null;
            /** @description По тегам, самые частые ошибки первыми. */
            precision_by_tag: components["schemas"]["TagPrecision"][];
            predictability?: components["schemas"]["TagPredictability"] | null;
            /** Format: int64 */
            reviewed_titles: number;
            /** Format: int64 */
            tags_reviewed: number;
            /**
             * Format: int64
             * @description Размечено без ошибок.
             */
            titles: number;
            /**
             * Format: int64
             * @description Из них «данных мало».
             */
            unknown: number;
        };
        TagRunView: {
            /**
             * Format: double
             * @description Расход на прогон, доллары.
             */
            cost: number;
            /** Format: date-time */
            created_at: string;
            /** Format: int32 */
            done: number;
            effort?: string | null;
            error?: string | null;
            /** Format: int32 */
            failed: number;
            /** Format: date-time */
            finished_at?: string | null;
            /** Format: int64 */
            id: number;
            /** @description `pilot` (выборка для проверки владельцем) или `batch` (боевая разметка каталога пакетами). */
            mode: string;
            model: string;
            /** Format: int32 */
            planned: number;
            /** @description `running`, `done` или `failed`. */
            status: string;
            vocab_version: string;
        };
        TagsOverview: {
            /** Format: int64 */
            max_run_titles: number;
            /** @description Модели, на которых можно запустить прогон. */
            models: string[];
            /**
             * Format: int64
             * @description Сколько тайтлов можно разметить сегодня.
             */
            titles_left_today: number;
            vocab_version: string;
            vocabulary: components["schemas"]["VocabEntry"][];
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
        /** @description Расход токенов одного ответа. */
        Usage: {
            /**
             * Format: int64
             * @description Вход, прочитанный из кэша.
             */
            cache_read: number;
            /**
             * Format: int64
             * @description Вход, записанный в кэш.
             */
            cache_write: number;
            /**
             * Format: int64
             * @description Вход, не взятый из кэша.
             */
            input: number;
            /**
             * Format: int64
             * @description Выход, включая размышления модели.
             */
            output: number;
        };
        /** @description Сколько пользователей в каждом фильтре (для счётчиков чипов; не зависит от поиска). */
        UserCounts: {
            /** Format: int64 */
            all: number;
            /** Format: int64 */
            blocked: number;
            /** Format: int64 */
            free: number;
            /** Format: int64 */
            pro: number;
        };
        UserList: {
            counts: components["schemas"]["UserCounts"];
            items: components["schemas"]["UserListItem"][];
            /**
             * Format: int64
             * @description Значение для `after` следующей страницы; нет — это конец списка.
             */
            next_after?: number | null;
        };
        UserListItem: {
            /** Format: date-time */
            created_at: string;
            display_name?: string | null;
            /**
             * Format: int64
             * @description Чем называть человека в остальных ручках админки: Telegram id, а без Telegram — минус `user_id`.
             */
            key: number;
            /** Format: date-time */
            last_active_at?: string | null;
            plan_code: string;
            plan_name: string;
            /** @description `active`, `blocked` или `deleted` (ждёт удаления). */
            status: string;
            /**
             * Format: int64
             * @description Нет — Telegram не привязан.
             */
            telegram_id?: number | null;
            /** Format: int64 */
            user_id: number;
            username?: string | null;
        };
        VibixSettings: {
            enabled: boolean;
            /** Format: int32 */
            interval_secs: number;
            /** Format: int32 */
            page_size: number;
        };
        /** @description Кто впервые пришёл на этой неделе и сколько из них было на сайте в следующие. */
        VisitCohort: {
            /** Format: int64 */
            people: number;
            /** @description По неделям после первой; недели, которые ещё не наступили, в список не входят. */
            returned: number[];
            /**
             * Format: date
             * @description Понедельник недели.
             */
            week: string;
        };
        VisitDay: {
            /** Format: date */
            day: string;
            /** Format: int64 */
            guests: number;
            /** Format: int64 */
            users: number;
            /** Format: int64 */
            views: number;
            /** Format: int64 */
            visits: number;
        };
        VisitDetails: {
            hits: components["schemas"]["VisitHit"][];
            /** @description Другие визиты того же посетителя, новые первыми. */
            others: components["schemas"]["VisitRow"][];
            /**
             * Format: int64
             * @description Сколько всего визитов посетителя хранится.
             */
            total: number;
            visit: components["schemas"]["VisitRow"];
        };
        /** @description Путь от гостя до постоянного пользователя. Гостей и вошедших мы не связываем, поэтому первые два шага это просто числа одного периода. */
        VisitFunnel: {
            /**
             * Format: int64
             * @description Из вошедших добавили аниме.
             */
            added: number;
            /**
             * Format: int64
             * @description Вошли через Telegram за период.
             */
            entered: number;
            /** Format: int64 */
            guests: number;
            /**
             * Format: int64
             * @description Из вошедших вернулись в другой день.
             */
            returned: number;
        };
        VisitHit: {
            /** Format: date-time */
            at: string;
            /** @description `view` — открыли страницу, `action` — что-то сделали. */
            kind: string;
            name: string;
            /** Format: int32 */
            seconds: number;
            /** @description Тайтл страницы, если он ещё есть в каталоге. */
            title?: string | null;
        };
        /** @description Визиты по часам недели. */
        VisitHour: {
            /** Format: int32 */
            hour: number;
            /** Format: int64 */
            visits: number;
            /**
             * Format: int32
             * @description 1 — понедельник, 7 — воскресенье.
             */
            weekday: number;
        };
        VisitList: {
            items: components["schemas"]["VisitRow"][];
            /**
             * Format: int64
             * @description Значение `before` для следующей страницы; пусто — это конец списка.
             */
            next?: number | null;
        };
        VisitPage: {
            /**
             * Format: int64
             * @description Сколько визитов начались и закончились на этой странице.
             */
            entries: number;
            /** Format: int64 */
            exits: number;
            page: string;
            /** Format: int64 */
            people: number;
            /**
             * Format: int64
             * @description Среднее активное время на просмотр, секунды.
             */
            seconds: number;
            /** Format: int64 */
            views: number;
        };
        VisitReport: {
            actions: components["schemas"]["VisitShare"][];
            browsers: components["schemas"]["VisitShare"][];
            /** @description Не зависит от выбранного периода: всегда последние недели. */
            cohorts: components["schemas"]["VisitCohort"][];
            countries: components["schemas"]["VisitShare"][];
            days: components["schemas"]["VisitDay"][];
            devices: components["schemas"]["VisitShare"][];
            funnel: components["schemas"]["VisitFunnel"];
            hours: components["schemas"]["VisitHour"][];
            /** Format: int64 */
            online: number;
            pages: components["schemas"]["VisitPage"][];
            /** @description Такой же отрезок перед этим. */
            previous: components["schemas"]["VisitTotals"];
            referrers: components["schemas"]["VisitShare"][];
            sources: components["schemas"]["VisitShare"][];
            systems: components["schemas"]["VisitShare"][];
            tags: components["schemas"]["VisitShare"][];
            titles: components["schemas"]["VisitTitle"][];
            totals: components["schemas"]["VisitTotals"];
        };
        VisitRow: {
            /** Format: int32 */
            actions: number;
            browser: string;
            country?: string | null;
            device: string;
            entry_page: string;
            exit_page: string;
            /** @description Начало случайного номера гостя: отличить одного гостя от другого. */
            guest?: string | null;
            /** Format: int64 */
            id: number;
            /** Format: date-time */
            last_at: string;
            name?: string | null;
            os: string;
            referrer: string;
            repeated: boolean;
            /** Format: int32 */
            seconds: number;
            source: string;
            /** Format: date-time */
            started_at: string;
            tag: string;
            /**
             * Format: int64
             * @description Пусто у гостя.
             */
            telegram_id?: number | null;
            /** Format: int32 */
            views: number;
        };
        /** @description Строка разреза: источник, страна, устройство и так далее. */
        VisitShare: {
            /** Format: int64 */
            count: number;
            key: string;
            /** Format: int64 */
            people: number;
        };
        VisitTitle: {
            /** Format: int64 */
            id: number;
            name: string;
            /** Format: int64 */
            people: number;
            /** Format: int64 */
            views: number;
        };
        /** @description Главные числа периода. */
        VisitTotals: {
            /**
             * Format: int64
             * @description Действия: поиск, добавление, вопрос маскоту и так далее.
             */
            actions: number;
            /**
             * Format: int64
             * @description Визиты из одной страницы без действий.
             */
            bounces: number;
            /**
             * Format: int64
             * @description Кто пришёл впервые за срок хранения.
             */
            newcomers: number;
            /** Format: int64 */
            people: number;
            /**
             * Format: int64
             * @description Секунд активного времени на все визиты.
             */
            seconds: number;
            /** Format: int64 */
            views: number;
            /** Format: int64 */
            visits: number;
        };
        VocabEntry: {
            key: string;
            /** @description `flag` или `level`. */
            kind: string;
            ru: string;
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
    admin_achievement_art: {
        parameters: {
            query?: {
                /** @description Разрешение иконки: 128, 256 (по умолчанию), 512 или 1024; отдаётся ближайший сохранённый уровень не меньше запрошенного. */
                size?: number;
            };
            header?: never;
            path: {
                icon_id: string;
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
    achievement_frames: {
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
                    "application/json": components["schemas"]["FrameView"][];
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
    upload_achievement_icon: {
        parameters: {
            query?: never;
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
                    "application/json": components["schemas"]["IconInfo"];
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
            /** @description Файл больше 8 МиБ */
            413: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    achievement_rules: {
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
                    "application/json": components["schemas"]["RuleView"][];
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
    put_achievement_rule: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description латиницей, 2..41 символ */
                code: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutRule"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RuleView"];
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
    achievement_titles: {
        parameters: {
            query: {
                /** @description Часть названия, не короче 2 символов. */
                q: string;
                /** @description `anime` (по умолчанию) или `manga`. */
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
                    "application/json": components["schemas"]["PickerItem"][];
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
    arena_status: {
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
                    "application/json": components["schemas"]["ArenaStatus"];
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
    arena_list_battles: {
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
                    "application/json": components["schemas"]["ArenaBattleList"];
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
    arena_start_battle: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ArenaStartBody"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaBattle"];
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
            /** @description Нет ни одной подключённой модели */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Исчерпан дневной лимит ходов */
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
    arena_get_battle: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор диалога */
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
                    "application/json": components["schemas"]["ArenaBattle"];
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
    arena_battle_turn: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор диалога */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ArenaTextBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaBattle"];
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
            /** @description Диалог уже оценён или ходов больше нет */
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
    arena_battle_vote: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор диалога */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ArenaVoteBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaBattle"];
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
            /** @description Диалог уже оценён */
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
    llm_connections: {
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
                    "application/json": components["schemas"]["Connections"];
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
    llm_connection_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutConnection"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Connections"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    llm_digest_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestModel"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Connections"];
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
    frame_test: {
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
                    "application/json": components["schemas"]["FrameTestState"];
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
    create_frame_test: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FrameTest"];
                };
            };
            /** @description В каталоге нет новых тайтлов, у которых хватает кадров */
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
            /** @description Источник кадров недоступен или выключен */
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
    put_frame_pickers: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutFramePickers"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FrameTestState"];
                };
            };
            /** @description Обе модели одинаковы */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Модель не подключена */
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
    ask_frame_models: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор набора */
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AskFrameModels"];
            };
        };
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FrameTest"];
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
            /** @description Мало отметок или опрос уже идёт */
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
    put_frame_mark: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор набора */
                id: number;
                /** @description Идентификатор кадра */
                frame: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutFrameMark"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FrameTest"];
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
            /** @description Моделей уже спросили */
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
    frame_picture: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор набора */
                id: number;
                /** @description Идентификатор кадра */
                frame: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Картинка */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "image/jpeg": unknown;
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
    arena_settings: {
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
                    "application/json": components["schemas"]["ArenaSettings"];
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
    arena_put_setting: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutArenaSetting"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaSettings"];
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
            /** @description Такой модели нет в настройках */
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
    arena_put_site_guard: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSiteGuard"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaSettings"];
                };
            };
            /** @description Такой модели нет в подключённых */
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
    arena_put_site_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutSiteModel"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ArenaSettings"];
                };
            };
            /** @description Такой модели нет в подключённых */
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
    arena_stats: {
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
                    "application/json": components["schemas"]["ArenaStats"];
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
    llm_usage: {
        parameters: {
            query: {
                /** @description Сколько последних дней по Москве, включая сегодня. */
                days: number;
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
                    "application/json": components["schemas"]["LlmUsage"];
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
    admin_franchise_coverage: {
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
                    "application/json": components["schemas"]["FranchiseCoverage"];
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
    admin_provider_switch: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Код источника: shikimori, anilist, mal, anilibria, annict, kitsu, yummyanime, mangaupdates */
                code: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProviderSwitchBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ProvidersHealth"];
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
            /** @description Источник нельзя включить: политика не допускает или нет учётных данных */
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
    admin_vibix_settings: {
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
                    "application/json": components["schemas"]["VibixSettings"];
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
    admin_save_vibix_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VibixSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VibixSettings"];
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
    admin_digest: {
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
                    "application/json": components["schemas"]["DigestStatus"];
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
    admin_save_digest: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DigestStatus"];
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
    admin_publish_digest: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestPublish"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DigestStatus"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_test_digest: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestTest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DigestStatus"];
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
    admin_update_digest: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DigestUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DigestStatus"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_csp_reports: {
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
                    "application/json": components["schemas"]["CspReportList"];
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
    admin_editorial: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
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
                    "application/json": components["schemas"]["EditorialStatus"];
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
    admin_editorial_save: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
    admin_editorial_generate: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialGenerate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_editorial_history: {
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
                    "application/json": components["schemas"]["EditorialPost"][];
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
    admin_mascot_memory: {
        parameters: {
            query?: {
                channel?: components["schemas"]["EditorialChannel"];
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
                    "application/json": components["schemas"]["MascotMemory"];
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
    admin_mascot_forget: {
        parameters: {
            query?: {
                channel?: components["schemas"]["EditorialChannel"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MascotForget"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MascotMemory"];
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
    admin_editorial_note: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialNote"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
    admin_editorial_publish: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialVersion"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_editorial_remove: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialRemoval"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
    admin_channel_schedule: {
        parameters: {
            query?: {
                channel?: components["schemas"]["EditorialChannel"];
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
                    "application/json": components["schemas"]["ChannelSchedule"];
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
    admin_save_channel_schedule: {
        parameters: {
            query?: {
                channel?: components["schemas"]["EditorialChannel"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SchedulePlan"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ChannelSchedule"];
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
    admin_editorial_topics: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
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
                    "application/json": components["schemas"]["EditorialTopics"];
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
    admin_editorial_topics_more: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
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
                    "application/json": components["schemas"]["EditorialTopics"];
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
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_editorial_topic: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path: {
                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialTopicVerdict"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialTopics"];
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
    admin_editorial_withdraw: {
        parameters: {
            query?: {
                rubric?: components["schemas"]["EditorialRubric"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditorialVersion"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EditorialStatus"];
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
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    admin_features: {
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
                    "application/json": components["schemas"]["FeaturesList"];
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
    admin_feature_switch: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Ключ функции: dub_subscriptions, recommendations */
                key: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProviderSwitchBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FeaturesList"];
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
    opinions_overview: {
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
                    "application/json": components["schemas"]["OpinionsOverview"];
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
    opinions_approve_clean: {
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
                    "application/json": components["schemas"]["ApprovedCount"];
                };
            };
        };
    };
    opinions_bulk: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OpinionBulk"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpinionsChanged"];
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
    opinions_preview: {
        parameters: {
            query: {
                model: string;
                limit: number;
                /** @description Языки через запятую: `ru,en`. */
                langs: string;
                /** @description Раздел каталога; без значения — аниме. */
                media?: components["schemas"]["MediaType"];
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
                    "application/json": components["schemas"]["OpinionPreview"];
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
            /** @description Такой модели нет */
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
    opinions_list_runs: {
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
                    "application/json": components["schemas"]["OpinionRun"][];
                };
            };
        };
    };
    opinions_start_run: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StartOpinionRun"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpinionRun"];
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
            /** @description Такой модели нет */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Запуск уже идёт или писать нечего */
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
    opinions_stop_run: {
        parameters: {
            query?: never;
            header?: never;
            path: {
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
                    "application/json": components["schemas"]["OpinionRun"];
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
    opinions_list_texts: {
        parameters: {
            query: {
                status: components["schemas"]["OpinionStatus"];
                /** @description Только один язык (`ru` или `en`). */
                lang?: string;
                /** @description Только с замечаниями проверки (`true`) или только без них (`false`). */
                flagged?: boolean;
                /** @description До 200, без значения 20. */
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
                    "application/json": components["schemas"]["OpinionList"];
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
    opinions_save_text: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                title_id: number;
                lang: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutOpinion"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpinionItem"];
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
        };
    };
    overview: {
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
                    "application/json": components["schemas"]["Overview"];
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
    admin_passkeys_list: {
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
                    "application/json": components["schemas"]["PasskeyView"][];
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
    admin_passkeys_add: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasskeyRegisterBody"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PasskeyView"];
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
            /** @description Ответ не прошёл проверку; `extra.reason = passkey` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Ключ уже зарегистрирован или достигнут предел */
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
    admin_passkeys_options: {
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
    admin_passkeys_remove: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Идентификатор ключа из списка */
                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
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
    payments_list: {
        parameters: {
            query?: {
                /** @description `all` (по умолчанию), `paid`, `refunded`, `failed`. */
                status?: string;
                /** @description Только платежи с аномалией (сохранены без выдачи доступа). */
                anomaly?: boolean;
                /** @description Telegram id плательщика (точно) или id платежа Telegram (по началу). */
                q?: string;
                /** @description Постраничный обход: id последнего платежа прошлой страницы (`next_after`). */
                after?: number;
                /** @description 1..=100, по умолчанию 25. */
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
                    "application/json": components["schemas"]["PaymentList"];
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
    get_co_watch_status: {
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
                    "application/json": components["schemas"]["CoWatchStatus"];
                };
            };
            /** @description Нужна админская сессия сайта */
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
    start_co_watch: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CoWatchStatus"];
                };
            };
            /** @description Нужна админская сессия сайта */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Загрузка уже идёт или Shikimori выключен */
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
    get_recommendation_evaluation: {
        parameters: {
            query?: {
                /** @description Словарь тегов: `v2` (действующий, по умолчанию) или `v3` (кандидат). */
                vocab?: string;
                /** @description Ограничить каталог тайтлами, размеченными боевым прогоном этой версии (сравнение словарей на одной выборке пилота). */
                only_tagged_in?: string;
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
                    "application/json": components["schemas"]["Evaluation"];
                };
            };
            /** @description Нужна админская сессия сайта */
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
    admin_stories: {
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
    admin_story: {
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
    admin_put_story: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description 1–64 символа a-z, 0-9 и дефис */
                slug: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutStory"];
            };
        };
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
    system: {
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
                    "application/json": components["schemas"]["SystemInfo"];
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
    tags_overview: {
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
                    "application/json": components["schemas"]["TagsOverview"];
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
    tags_start_batch: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StartBatch"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TagRunView"];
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
            /** @description Такой модели нет */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Пакет уже идёт или размечать нечего */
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
    tags_batch_preview: {
        parameters: {
            query: {
                model: string;
                /** @description Сколько тайтлов взять; без значения — все ещё не размеченные. */
                limit?: number;
                /** @description Версия словаря (`v2` или `v3`); без значения — действующая. */
                vocab_version?: string;
                /** @description Пилотная выборка: франшизы вашего дневника и столько случайных голов франшиз. */
                sample_heads?: number;
                /** @description Раздел каталога; без значения — аниме. */
                media?: components["schemas"]["MediaType"];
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
                    "application/json": components["schemas"]["BatchPreview"];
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
            /** @description Такой модели нет */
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
    tags_manual_import: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ManualImport"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ManualImportResult"];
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
    tags_manual_instructions: {
        parameters: {
            query?: {
                /** @description Версия словаря (`v2` или `v3`); без значения — действующая. */
                vocab_version?: string;
                /** @description Раздел каталога; без значения — аниме. */
                media?: components["schemas"]["MediaType"];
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
                    "application/json": components["schemas"]["ManualInstructions"];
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
    tags_manual_next: {
        parameters: {
            query?: {
                /** @description Версия словаря (`v2` или `v3`); без значения — действующая. */
                vocab_version?: string;
                /** @description Пилотная выборка: франшизы вашего дневника и столько случайных голов франшиз (как у пакетной разметки). */
                sample_heads?: number;
                /** @description Раздел каталога; без значения — аниме. */
                media?: components["schemas"]["MediaType"];
                /** @description Сколько карточек в порции (1–100, по умолчанию 40). */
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
                    "application/json": components["schemas"]["ManualCards"];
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
    tags_list_runs: {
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
                    "application/json": components["schemas"]["TagRunView"][];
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
    tags_start_run: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StartRun"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TagRunView"];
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
            /** @description Такой модели нет */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Исчерпан суточный предел тайтлов */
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
    tags_get_run: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Прогон */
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
                    "application/json": components["schemas"]["TagRunView"];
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
    tags_run_metrics: {
        parameters: {
            query?: {
                /** @description Второй прогон для сравнения согласованности (та же модель ещё раз или другая). */
                compare?: number;
            };
            header?: never;
            path: {
                /** @description Прогон */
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
                    "application/json": components["schemas"]["TagRunMetrics"];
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
    tags_review_page: {
        parameters: {
            query?: {
                /** @description Только ещё не проверенные. */
                unreviewed?: boolean;
                offset?: number;
                /** @description 1–50, по умолчанию 10. */
                limit?: number;
            };
            header?: never;
            path: {
                /** @description Прогон */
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
                    "application/json": components["schemas"]["TagReviewPage"];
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
    tags_review_save: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Прогон */
                id: number;
                /** @description Тайтл */
                title_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PutTagReview"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TagReviewItem"];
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
        };
    };
    users_list: {
        parameters: {
            query?: {
                /** @description Поиск: Telegram id точно, имя или @ник по вхождению (регистр не важен). Пусто — все. */
                q?: string;
                /** @description `all` (по умолчанию), `pro` (платный тариф, в том числе подарок), `free`, `blocked`. */
                filter?: string;
                /** @description Постраничный обход: внутренний id последнего пользователя прошлой страницы (`next_after`). */
                after?: number;
                /** @description 1..=100, по умолчанию 25. */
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
                    "application/json": components["schemas"]["UserList"];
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
    view_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя; у аккаунта без Telegram — минус его `user_id` */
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
    user_achievements: {
        parameters: {
            query?: {
                /** @description Календарный год с 1900 по текущий. Без параметра — за всё время. */
                year?: number;
            };
            header?: never;
            path: {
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
                    "application/json": components["schemas"]["Achievements"];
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
    set_user_achievement: {
        parameters: {
            query?: {
                /** @description Календарный год с 1900 по текущий. Без параметра — за всё время. */
                year?: number;
            };
            header?: never;
            path: {
                telegram_id: number;
                code: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SetAchievement"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AchievementChange"];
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
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    user_block: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя; у аккаунта без Telegram — минус его `user_id` */
                telegram_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReasonBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BlockResult"];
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
    grant: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя; у аккаунта без Telegram — минус его `user_id` */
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
    user_unblock: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Telegram id пользователя; у аккаунта без Telegram — минус его `user_id` */
                telegram_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReasonBody"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BlockResult"];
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
    admin_visits: {
        parameters: {
            query?: {
                /** @description Сколько последних дней, считая сегодняшний: 1..=90. */
                days?: number;
                who?: "guest" | "user";
                /** @description Показать и администраторов. */
                staff?: boolean;
                /** @description Только из этого источника. */
                source?: string;
                /** @description Визиты одного пользователя по Telegram id; администратор показывается и без `staff`. */
                telegram_id?: number;
                /** @description Номер последнего визита прошлой страницы. */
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
                    "application/json": components["schemas"]["VisitList"];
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
    admin_visit_export: {
        parameters: {
            query?: {
                /** @description Сколько последних дней, считая сегодняшний: 1..=90. */
                days?: number;
                who?: "guest" | "user";
                /** @description Показать и администраторов. */
                staff?: boolean;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description CSV с заголовком, UTF-8 с BOM */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/csv": string;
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
    admin_visit_report: {
        parameters: {
            query?: {
                /** @description Сколько последних дней, считая сегодняшний: 1..=90. */
                days?: number;
                who?: "guest" | "user";
                /** @description Показать и администраторов. */
                staff?: boolean;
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
                    "application/json": components["schemas"]["VisitReport"];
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
    admin_visit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Номер визита */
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
                    "application/json": components["schemas"]["VisitDetails"];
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
}
