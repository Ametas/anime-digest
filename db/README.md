# База данных

PostgreSQL **18** (`postgres:18-alpine`, версия зафиксирована владельцем: `.claude/SPECS.md`, «Решение: версия Postgres»). SQL проверен также на 16 и 19. Ревью схемы с замерами и находками — [`REVIEW.md`](REVIEW.md).
Расширение одно, `pg_trgm` (поиск названий). Миграции — формат sqlx, лежат в [`api/migrations`](../api/migrations)
и вшиваются в бинарник api (`sqlx::migrate!`), применяются при его старте.

| Миграция | Что делает |
|---|---|
| `0001_create_users` | стартовая таблица для проверки цепочки (заменена в `0002`) |
| `0002_hub` | схема `hub`: пользователи, identities, боты, настройки, outbox, аудит, `ensure_user`. Удаляет `public.users` из `0001` |
| `0003_billing` | схема `billing`: тарифы, фичи, подписки, платежи, счётчики, view `v_user_plan` и `v_user_features` |
| `0004_catalog` | схема `catalog`: жанры, тайтлы, названия с триграм-индексом. Проверяет локаль БД |
| `0005_diary` | схема `diary`: записи, события, настройки, задачи импорта |
| `0006_seed` | бот `diary`, тарифы `free`/`pro`, фичи `diary.*` (**значения-заглушки**, см. ниже) |
| `0007_review_fixes` | правки по ревью: генератор `referral_code` избегает коллизий |
| `0008_hub_domain` | домен хаба: реферальные коды, настройки, события (см. «Миграция 0008») |
| `0009_diary_module` | модуль «Дневник»: популярность, нормализованные названия, снимки импорта (см. «Миграция 0009») |
| `0010_catalog_providers` | каталог не зависит от источника: реестр провайдеров, соответствия id, записи источников, расписание двух видов, карантин (см. «Миграция 0010») |
| `0011_diary_add_origin` | происхождение соответствия `diary_add`: тайтл появился в каталоге, потому что пользователь добавил результат живого поиска (расширен `CHECK`: `not valid` и отдельная проверка слабой блокировкой, идемпотентно) |
| `0022_title_source_prefs` | `diary.title_source_prefs`: источник данных конкретного тайтла у пользователя (перекрывает общий `diary.settings.preferred_source` только для этого тайтла); каскад от пользователя и тайтла |
| `0024_diary_watch_links` | ссылка «где смотрел» у записи дневника: `diary.watch_links` (одна на «пользователь × тайтл», каскад от записи) и `diary.watch_sites` (вердикт модерации по хосту: `pending`/`approved`/`rejected`, первая ссылка как образец) |
| `0025_moderation_bot` | бот `moderation` в реестре `hub.bots` (без строки не работают `PUT /v1/bots/self` и состояние «пользователь × бот») |
| `0023_friends_default_level` | `friends.settings.default_level` (общий уровень показа друзьям, по умолчанию `none`) и `friends.grants.level` теперь nullable: `NULL` — «как у всех» (действует общий уровень), значение — личная настройка для друга, она выше общей; прежние строки остаются личными |
| `0036_arena` | схема `arena` (админка, R6): `battles` (владелец, пара моделей A/B, системный контекст как его видели модели, одна оценка `a/b/tie/bad` на диалог), `turns` (запрос, ответы или ошибки сторон, токены, задержка, стоимость на момент хода); каскадом от `hub.users`. Внутренний инструмент выбора модели, пользователям недоступен |
| `0037_arena_prompt_version` | `arena.battles.prompt_version` (версия системного промпта, у старых диалогов `v1`): сводка арены группируется по версии промпта и модели |
| `0038_arena_effort` | `arena.model_settings` (усилие Claude по моделям, правится из админки) и `arena.battles.effort_a/effort_b` (усилие сторон на момент диалога; `null` — умолчание модели): сводка арены группируется и по нему |
| `0039_title_tags` | теги каталога (R10, пилот): `catalog.tag_runs` (прогон модели: модель, усилие, версия словаря, счётчики, стоимость), `tag_run_titles` (vibe, свободные слова, `unknown`, расход), `title_tags` (тег, уровень 0–3, уверенность, источник `text/memory`), `tag_reviews` и `tag_review_notes` (оценка владельца «верно/неверно» и «чего не хватает»); словарь и его версия живут в коде |
| `0040_tag_batches` | боевая разметка пакетами: `tag_runs.mode` (`pilot`/`batch`), `catalog.tag_run_batches` (пакеты Message Batches у поставщика и их состояние), `title_tags.confidence` и `source` допускают NULL (в компактном ответе их нет) |
| `0041_current_title_tags` | представление `catalog.current_title_tags`: теги самого свежего успешного боевого прогона тайтла и версия словаря (читается подбором; пилотные прогоны не входят) |
| `0042_recommendation_dismissals` | `diary.recommendation_dismissals`: тайтлы, скрытые пользователем кнопкой «Не интересно» в подборе (одна строка на «пользователь × тайтл», каскад от пользователя и тайтла); скрытие действует на всю франшизу тайтла и снимается удалением строки; в дневник и статистику не пишется |
| `0043_current_title_tags_per_vocab` | `catalog.current_title_tags` берёт самый свежий успешный боевой прогон тайтла отдельно для каждой версии словаря: пилот нового словаря не прячет теги действующего |
| `0044_site_stories` | `hub.site_stories` хранит [истории сайта и новости](../docs/stories.md). Слайды и версия публикации обновляются одной транзакцией вместе с аудитом |
| `0045_profile_settings` | `friends.profile_settings`: выключатели блоков профиля для друзей (итоги, «смотрит», любимое, жанры, активность, общие друзья); нет строки — всё включено, действует поверх уровня доступа друзей |
| `0046_achievement_overrides` | `diary.achievement_overrides` хранит решение администратора для пользователя, периода и кода награды. Нулевой год обозначает всю историю. При сбросе решения строка удаляется, запись аудита остаётся |
| `0047_achievement_rules_unlocks` | `diary.achievement_unlocks` (выданные награды с датой, не пропадают), `diary.achievement_rules` (правила секретных наград как данные: виды `titles`, `genre_completed`, `dropped_early`, `returned`, `planned_pile`) и `friends.profile_settings.show_achievements` |
| `0048_achievement_constructor` | конструктор наград: `diary.achievement_icons` и `achievement_icon_levels` (загруженные иконки, PNG уровней 128/256/512/1024), у `achievement_rules` поля `icon_id`, `hint`, `replies`, иконка `custom` и вид правила `franchise_complete` |
| `0050_title_similar` | «с этим смотрят»: `catalog.title_similar` (списки похожих Shikimori — тайтл, похожий тайтл каталога, место в списке) и `catalog.title_similar_state` (когда загружен список, сколько в нём тайтлов и сколько нашлось в каталоге); каскадом от `catalog.titles` |
| `0051_arena_solo` | одиночный диалог арены: `arena.battles.model_b` может быть пустым (подключена одна модель), оценка такого диалога `good`/`bad`, у ходов нет стороны «B»; правило, когда диалог одиночный, — в API |
| `0052_ai_chat` | ИИ-чат маскота на сайте: `arena.site_model` (одна строка, `id = 1`) — модель, выбранная в админке для всех пользователей; фича тарифа `recommend.ai_turns_day` (лимит в сутки: Free выключена, Pro — 30); подключена ли модель, проверяет API |
| `0021_friends` | схема `friends`: `links` (одна связь на пару, `user_a < user_b`), `invites` (хеш кода, срок, использования, отзыв), `invite_uses`, `blocks`, `grants` (уровень видимости по направлению: `none/list/ratings/history`, приём рекомендаций), `settings` (alias, общий приём), `shares` (рекомендация тайтла без текста, состояния `pending/accepted/declined/expired/withdrawn`), `notices` (очередь уведомлений); фичи тарифов `friends.max_friends`, `friends.invites_day`, `friends.shares_day` (**значения-заглушки**); всё каскадом от `hub.users`, на каталог — `restrict`. Подробно: `docs/friends-design.md` |
| `0020_diary_list_rating` | `diary.settings.list_rating` (1..10): фильтр списка по своей оценке в запоминаемом виде списка (переход из статистики) |
| `0019_diary_list_view` | `diary.settings.list_status`, `list_sort`, `list_genre`: вид списка дневника, который помнит API (вкладка, сортировка, жанр; null — «все») |
| `0018_notify` | схема `notify`: `subscriptions` (подписка на выход серий: состояния active/finishing/done/cancelled), `deliveries` (одно уведомление на «подписка × серия», реакция `acked_at`, напоминание `reminded_at`), `settings` (время уведомления Pro), `title_checks` (когда воркер обновлял тайтл); фичи тарифов `diary.notify_subscriptions` (лимит) и `diary.notify_custom_lead` (флаг Pro) |
| `0035_franchise_side_checked` | `catalog.franchises.side_checked_at`: когда воркер последний раз пытался определить у франшизы основную и побочную истории (не чаще раза в сутки на франшизу; задача `franchise_flags`) |
| `0017_franchise_title_side_story` | `catalog.franchise_titles.side_story` (`true` — побочная история, `false` — основная, `null` — не известно): признак по связям источника, по которому экран франшизы дневника фильтрует «только основную историю» без обращения к источнику |
| `0016_main_story_only` | `diary.settings.main_story_only` (по умолчанию `false`): во франшизах только основная история; действует на состав франшизы и «добавить весь состав» (запрос может переопределить `main_only`) |
| `0015_franchise_blocks` | `catalog.franchise_blocks`: тайтлы, которые админ вынул из франшизы и которым запрещена автоматическая привязка (не по слагу, не по составу другого источника, не мостом между франшизами) |
| `0014_franchises` | франшизы как сущность каталога: `catalog.franchises`, `franchise_titles` (тайтл — не более чем в одной), `franchise_keys` (ключ франшизы у источника → франшиза каталога); в `diary.settings` — `group_franchises` (по умолчанию `true`) и `preferred_source`; наполнение франшиз по слагам Shikimori из `source_records` (идемпотентно) |
| `0012_diary_dub_subscriptions` | подписки на выход русской озвучки: `diary.dub_subscriptions`, журнал уведомлений `diary.dub_notifications` (идемпотентность по паре «подписка × серия»), фича тарифа `diary.dub_subscriptions` |
| `0056_channel_digest` | `hub.digest_settings` и `hub.channel_digest` — выключенное по умолчанию расписание, тесты без ID канала, один публичный выпуск на московскую дату и ID сообщений для замены закрепа |
| `0057_digest_rich` | Rich Markdown, реплика автора, временный снимок серий для генерации и метка последнего пятиминутного события воркера |
| `0058_digest_preparation` | Фоновая подготовка дайджеста, версия захвата, JPEG и время сборки |
| `0059_achievement_mascot_replies` | Реплики достижений привязаны к общим маскотам сервиса |
| `0060_llm_connections` | Подключения моделей, зашифрованные ключи и выбор модели дайджеста |
| `0061`–`0071` (`editorial_*`, `channel_memory`, `llm_usage`) | Рубрики канала, выпуски и их версии, темы, новости, память редакции, журнал расходов моделей. Подробности — [docs/editorial.md](../docs/editorial.md) |
| `0072_forced_editions` | `forced` у `hub.editorial_posts` и `hub.channel_digest` — выпуск вне расписания: без одобрения, не входит в «один в день» и лимиты автосбора |
| `0073_channel_posts` | `hub.channel_posts` — реестр постов канала: чьи, когда проверены и удалены; `hub.channels` — имя публичного канала для ссылок |
| `0074_channel_schedule` | Время выхода рубрик и дайджеста (`publish_minute`, минуты от полуночи по Москве), дайджест без одобрения (`auto`), пауза канала (`paused_until`); рубрике можно не назначать ни одного дня |
| `0075_topic_stock` | Запас тем рубрики: `topics_target` — сколько держать, `topics_auto` — без одобрения владельца |
| `0076_mascot_reactions` | `reaction` у версий выпусков и дайджеста — реакция коллеги под постом; `reactions` — как часто; `channel_posts.forgotten` — маскоты не вспоминают пост |
| `0077_reaction_verdict` | `reaction_verdict` у версий и дайджеста — почему реакция есть или нет; режим «через пост» заменён на `apt` (по делу) |
| `0078_bot_visibility` | `hub.bots.visible` — показывать ли бота людям (сайт, бот-хаб), по умолчанию скрыт; бот `announcer` в реестре |
| `0079_popular_today` | индекс отметок серий по времени (`diary.events`) для «Популярного сегодня» |
| `0080_digest_alarm` | убрана метка пятиминутного таймера дайджеста `digest_settings.last_tick`: API сам спит до следующего события |
| `0081_cover_pose` | `pose` у версий выпусков и дайджеста — поза маскота на обложке |
| `0082_site_guard` | `arena.site_guard` (одна строка, `id = 1`) — модель, которая проверяет вопросы в чате маскота; нет строки — выбирается сама, `model` пуст — проверка выключена |
| `0083_mascot_favorites` | `diary.mascot_picks` (что маскот посоветовал человеку в чате), вид правила `mascot_favorite` и 13 наград «Любимец маскота» |
| `0084_secret_favorites` | `achievement_rules.secret` (секретность — настройка правила), вид `awards` (собрать награды), «Любимец редакции» |
| `0085_site_visits` | посещения сайта: `hub.site_visits`, `hub.site_hits`, `hub.site_daily` (ниже) |
| `0086_bot_mini_app` | `hub.bots.mini_app` — включён ли у бота главный миниапп |
| `0087_manga` | манга: `titles.chapters_total` и `volumes_total`, статусы выхода `paused` и `discontinued`, `entries.progress_volumes`, событие `volumes`, лимит `diary.max_manga_entries` (500 на Free) |
| `0088_manga_import` | импорт списка манги: раздел задачи `import_jobs.media_type`, прочитанные тома `import_items.progress_volumes` |
| `0089_import_for_everyone` | импорт списка открыт на бесплатном тарифе |
| `0090_not_adult_by_mistake` | перепроверка аниме, скрытых только отметкой `isCensored` без других признаков 18+ («Тетрадь смерти») |
| `0091_adult_by_genres` | перепроверка аниме и манги, скрытых без взрослого жанра и рейтинга `rx`: 18+ теперь решают жанры |
| `0092_erotica_up_to_r_plus` | жанр Erotica больше не 18+ у аниме с рейтингом до R+: перепроверка скрытых тайтлов |
| `0093_manga_series` | подбор манги: `catalog.titles.series_key` — слаг истории у Shikimori, общий с франшизой аниме (`story_of!`); у аниме пусто, во франшизы манга по-прежнему не входит |
| `0094_manga_sequels` | продолжения манги: `catalog.manga_sequels` (манга → номер следующей части у Shikimori и когда его запрашивали) и view `catalog.v_manga_sequels` (пары, где обе части есть в каталоге); каскадом от `catalog.titles` |
| `0095_chapter_releases` | вышедшие главы: источник `mangaupdates`, вид события `chapter_en` в `catalog.schedule_events`, `catalog.chapter_lookups` (когда искали серию по названию и загружали прошлые главы); каскадом от `catalog.titles` |
| `0096_support` | первая версия поддержки (обращения в канале), заменена в `0097` |
| `0097_support_topics` | поддержка в топиках: `hub.support_threads` (топик человека в группе команды и состояние `open`/`closed`/`spam`) и `hub.support_posts` (копия в топике → сообщение человека). Текста переписки нет, каскад от пользователя. Подробнее — [docs/support.md](../docs/support.md) |
| `0098_anime_manga_links` | связь аниме с мангой: `catalog.anime_sources` (номера первоисточников у Shikimori) и представление `v_anime_sources`, `catalog.titles.origin` (откуда сюжет), `catalog.anime_coverage` (заметки MangaUpdates о главах, которые рассказало аниме). Подробнее — [docs/manga/anime-link.md](../docs/manga/anime-link.md) |
| `0099_manga_invite` | приглашение в мангу: `diary.entries.known_chapters` (сколько первых глав знакомы только по аниме, в прочитанные не входят) и `diary.manga_invites_declined` (кто ответил «Не сейчас»). Подробнее — [docs/manga/anime-link.md](../docs/manga/anime-link.md) |
| `0100_manga_channel` | рубрики канала манги в `hub.editorial_rubrics` (`manga_*`); «Свой пост» обоих каналов не ограничен одним в день. Подробнее — [docs/manga/channel.md](../docs/manga/channel.md) |
| `0101_manga_channel_rubrics` | остальные рубрики канала манги (`manga_details`, `manga_thoughts`, `manga_microscope`, `manga_recap`, `manga_news`) с моделями одноимённых рубрик аниме; `hub.editorial_news.media_type` — о чём новость |
| `0102_manga_seasons` | `catalog.anime_coverage.status` — состояние манги у MangaUpdates дословно: по нему главы, посчитанные внутри сезонов манхвы, переводятся в общий счёт |
| `0103_frame_tests` | проверка моделей на кадрах: `arena.frame_tests` (набор кадров снимком, отметки владельца, когда спросили модели) и `arena.frame_answers` (ответ модели по тайтлу, два показа в разном порядке) |
| `0104_channel_slides` | карусель постов: `hub.editorial_versions.slides` (JPEG слайдов, стираются после отправки) и `slides_note`, `hub.editorial_posts.shown_frames` (какие кадры уже показывали), `arena.frame_pickers` (одна строка, `id = 1`) — главная и вторая модель для кадров; нет строки — лучшие по проверке |
| `0105_index_now` | уведомления поисковиков: `catalog.index_now_key` (открытый ключ, одна строка) и `catalog.index_now_pages` — о каких страницах тайтлов уже сообщили и отпечаток их содержимого |
| `0106_clean_descriptions` | чистка сохранённых описаний (тайтлы и записи источников): `[[слово]]`, оригиналы имён в скобках, неразрывные и лишние пробелы; правила те же, что в `clean_description` |
| `0107_user_dubs` | `hub.users.dubs` (`ru`, `none`, пусто — «как язык»): предлагать ли русскую озвучку. Правило — макрос `ru_dubs!` в API, `docs/i18n-design.md` |
| `0108_title_texts` | `catalog.title_texts`: название и описание тайтла на другом языке, автор описания (`credit`), когда проверяли; заполняет воркер из Kitsu, `docs/i18n-design.md` |
| `0109_oauth_logins` | вход через Google и Discord: `hub.identities.provider` принимает `google` и `discord`, у человека не больше одного аккаунта каждого сервиса; `docs/logins.md` |
| `0110_mascot_opinions` | «Мнение маскота»: `catalog.opinion_runs` (запуски генерации из админки, одновременно идёт один) и `catalog.mascot_opinions` (текст на языке, маскот, замечания проверки, `draft`/`approved`/`rejected`; на сайте только `approved`), `docs/mascot-opinions.md` |
| `0111_characters` | главные герои аниме и японская озвучка: `catalog.characters`, `catalog.people`, связи `title_characters` и `character_voices`, `title_characters_state` (когда спрашивали героев тайтла); заполняет воркер с Shikimori, `docs/characters.md` |
| `0112_title_cast` | кто из сэйю озвучил героя именно в этом аниме: состав от Annict `catalog.title_cast`, `title_cast_state` (когда спрашивали) и сверенный с героями итог `title_voices`; заполняет воркер, `docs/characters.md` |
| `0113_index_now_sent` | `catalog.index_now_sent` вместо `index_now_pages`: о каких страницах сайта (не только тайтлах) уже сообщили поисковикам; страница — `title:{id}` или путь, отправленное перенесено |
| `0114_opinion_voices` | кто из маскотов говорит о тайтле (`catalog.opinion_voices`): выбор модели с причиной или владельца |

## Запуск и проверка

```bash
make db-up        # поднять только Postgres (dev: доступен на 127.0.0.1:5432)
make db-migrate   # sqlx migrate run (нужен sqlx-cli; адрес из .env)
make db-reset     # пересоздать БД с нуля и применить миграции (данные удаляются)
make db-psql      # psql в контейнере
make test-db      # интеграционные тесты схемы; сам поднимает временный Postgres в Docker
```

sqlx-cli: `cargo install sqlx-cli --locked --no-default-features --features rustls,postgres`. Адрес для `db-migrate` и `db-reset`:
`DATABASE_URL_HOST` из `.env` (или собирается из `POSTGRES_*`). В обычном режиме compose Postgres порт наружу **не публикует**; `make db-up`
использует dev-файл, где он проброшен только на `127.0.0.1`.

`make test-db` берёт образ из `PG_IMAGE` (по умолчанию `postgres:18-alpine`; разово проверить другую версию: `PG_IMAGE=postgres:16-alpine make test-db`). Если задан `DATABASE_URL`, использует его
(в CI это сервис `postgres`). Каждый тест получает свежую базу с применёнными миграциями (`#[sqlx::test]`), обычный
`cargo test` БД не требует: тесты спрятаны за feature `db-tests`.

**Локаль базы.** Базу надо создавать с UTF-8 локалью, например `en_US.utf8` (по умолчанию в образах `postgres`) или `C.utf8`.
В локали `C` триграммы кириллицы пустые, и поиск по русским названиям молча ничего не находит. Миграция `0004` проверяет это
и падает с понятным сообщением. Создание базы вручную:
`createdb --encoding=UTF8 --locale=en_US.utf8 --template=template0 anime`.

## Схемы

Отдельная схема Postgres на каждый домен; каждый будущий бот получает свою.

* **`hub`** — ядро, владеет пользователем: `users`, `identities` (способы входа), `bots` (реестр), `user_bots`
  (кому можно писать от имени бота), `user_settings` (общие настройки), `outbox` (транзакционный outbox), `audit_log`
  (без внешних ключей, живёт дольше пользователей), `admin_passkeys` (публичные ключи WebAuthn администраторов сайта, миграция 0031; роль
  администратора она не задаёт: админ — тот, кто администратор чата модерации), `feature_flags` (переключатели функций из админки, миграция 0033: `key`, `enabled`, кто и когда; значение «по умолчанию» берётся из `.env`, строка в таблице сильнее). Функции `hub.ensure_user(provider, external_id, username, display_name)`,
  `hub.ensure_user_ex(...)` (то же + реферальный код, возвращает признак создания) и `hub.emit_event(topic, user_id, data)`.
* **`billing`** — единая подписка на всю экосистему: `plans`, `features`, `plan_features`, `user_feature_overrides`,
  `subscriptions`, `payments`, `usage_counters` и два view.
* **`catalog`** — общий каталог, принадлежит системе: `titles`, `title_names`, `genres`, `title_genres`, слой источников (`providers`, `provider_switches` (включён ли источник, миграция 0032: строка сильнее `CATALOG_PROVIDERS`, но не сильнее политики и ключей), `title_external_ids`, `source_records`, `schedule_events`, `quarantine`, `match_overrides`, `genre_aliases`) и франшизы (`franchises`, `franchise_titles`, `franchise_keys`; названия у франшизы нет — его берут у первого по выходу сезона; слияние франшиз и привязка тайтлов — в API, `services/catalog/franchise_link.rs`).
* **`diary`** — «Дневник просмотра»: `entries`, `events`, `settings`, `import_jobs`.

Бизнес-правила (автозавершение на последней серии, `planned` → `watching`, проверка лимитов) в БД **не** живут: они в слое
сервисов API. БД защищает только целостность.

## Диаграмма связей

```mermaid
erDiagram
    HUB_USERS ||--o{ HUB_IDENTITIES : "cascade"
    HUB_USERS ||--o| HUB_USER_SETTINGS : "cascade"
    HUB_USERS ||--o{ HUB_USER_BOTS : "cascade"
    HUB_USERS |o--o{ HUB_USERS : "referred_by (set null)"
    HUB_BOTS ||--o{ HUB_USER_BOTS : "restrict"
    HUB_BOTS ||--o{ BILLING_FEATURES : "restrict"
    HUB_BOTS ||--o{ BILLING_PAYMENTS : "restrict"

    BILLING_PLANS ||--o{ BILLING_PLAN_FEATURES : "cascade"
    BILLING_FEATURES ||--o{ BILLING_PLAN_FEATURES : "cascade"
    BILLING_FEATURES ||--o{ BILLING_USER_FEATURE_OVERRIDES : "cascade"
    BILLING_FEATURES ||--o{ BILLING_USAGE_COUNTERS : "cascade"
    BILLING_PLANS ||--o{ BILLING_SUBSCRIPTIONS : "restrict"
    HUB_USERS ||--o{ BILLING_SUBSCRIPTIONS : "cascade"
    HUB_USERS ||--o{ BILLING_USER_FEATURE_OVERRIDES : "cascade"
    HUB_USERS ||--o{ BILLING_USAGE_COUNTERS : "cascade"
    HUB_USERS |o--o{ BILLING_PAYMENTS : "set null"
    BILLING_SUBSCRIPTIONS |o--o{ BILLING_PAYMENTS : "set null"

    CATALOG_TITLES ||--o{ CATALOG_TITLE_NAMES : "cascade"
    CATALOG_TITLES ||--o{ CATALOG_TITLE_GENRES : "cascade"
    CATALOG_GENRES ||--o{ CATALOG_TITLE_GENRES : "restrict"

    HUB_USERS ||--o{ DIARY_ENTRIES : "cascade"
    HUB_USERS ||--o{ DIARY_EVENTS : "cascade"
    HUB_USERS ||--o| DIARY_SETTINGS : "cascade"
    HUB_USERS ||--o{ DIARY_IMPORT_JOBS : "cascade"
    CATALOG_TITLES ||--o{ DIARY_ENTRIES : "restrict"
    CATALOG_TITLES ||--o{ DIARY_EVENTS : "restrict"

    HUB_OUTBOX { bigint id PK }
    HUB_AUDIT_LOG { bigint id PK }
```

`hub.outbox`, `hub.audit_log` и `hub.csp_reports` (сводка отчётов CSP браузеров по сигнатурам, без данных пользователей; миграция 0055) связей не имеют намеренно.

**Посещения сайта** (миграция 0085, `docs/analytics.md`): `hub.site_visits` принадлежит либо пользователю (каскад при удалении), либо гостю со случайным номером, `hub.site_hits` хранит события внутри визита (каскад от визита, тайтл при удалении обнуляется), `hub.site_daily` хранит дневные счётчики без людей и связей не имеет.

## Каскады

| Удаляем | Зависимая таблица | Поведение |
|---|---|---|
| `hub.users` | `identities`, `user_settings`, `user_bots`, `billing.subscriptions`, `billing.user_feature_overrides`, `billing.usage_counters`, `diary.entries`, `diary.events`, `diary.settings`, `diary.import_jobs` | **CASCADE** |
| `hub.users` | `billing.payments.user_id` | **SET NULL** (финансовая история остаётся обезличенно) |
| `hub.users` | `hub.users.referred_by` | **SET NULL** |
| `hub.users` | `hub.site_visits` → `hub.site_hits` | CASCADE (история посещений) |
| `billing.subscriptions` | `billing.payments.subscription_id` | **SET NULL** |
| `catalog.titles` | `diary.entries`, `diary.events` | **RESTRICT** (тайтл с записями удалить нельзя) |
| `catalog.titles` | `title_names`, `title_genres` | CASCADE (внутренности каталога) |
| `catalog.genres` | `title_genres` | **RESTRICT** |
| `hub.bots` | `user_bots`, `billing.payments`, `billing.features` | **RESTRICT** |
| `billing.plans` | `billing.subscriptions` | **RESTRICT** |
| `billing.plans` | `plan_features` | CASCADE |
| `billing.features` | `plan_features`, `user_feature_overrides`, `usage_counters` | CASCADE |

Две важные детали:

* **Код ошибки `RESTRICT` зависит от версии Postgres:** на 16 это `23503` (`foreign_key_violation`), на 18 и 19 — `23001`
  (`restrict_violation`). API при маппинге ошибок должен обрабатывать оба кода. Остальные: `23505` — уникальность, `23514` — CHECK.
* `hub.outbox` и `hub.audit_log` не удаляются вместе с пользователем: у них нет ключей на `hub.users`.

### Удаление аккаунта (для будущей реализации)

Рабочий сценарий: сначала `users.status = 'deleted'` и `deleted_at = now()`; фоновая задача после периода ожидания делает
`DELETE FROM hub.users WHERE status = 'deleted' AND deleted_at < now() - <период>`. Каскады сами уберут всё персональное,
платежи останутся с `user_id = NULL`. Саму задачу и период ожидания ещё предстоит написать и выбрать.
До физического удаления `ensure_user` вернёт существующего пользователя со статусом `deleted`: слой API обязан это проверять.

## Единая подписка (billing)

Принцип: **тариф один на пользователя и действует во всех ботах**. Лимиты хранятся в данных, а не в коде ботов; новый бот
добавляет свои ключи фич миграцией. **Лимиты проверяет API, не БД**: ограничения БД защищают только целостность.

* `plans` (`free`, `pro`) — `rank` уникален, больше значит выше; `period_days = NULL` — бессрочный.
* `features` — ключ вида `<бот>.<фича>` (`diary.max_entries`); `kind`: `flag` или `limit`.
* `plan_features` — значение фичи в тарифе: `enabled`, `int_limit` (`NULL` при `enabled` = безлимит).
* `user_feature_overrides` — персональное исключение (ручная выдача, компенсация); **полностью заменяет** значение тарифа,
  действует до `expires_at`.
* `subscriptions` — у пользователя может быть несколько (платная и подарочная одновременно).
* `usage_counters` — суточные и месячные счётчики; `period_start` — первый день периода.

**Эффективный тариф** (`billing.v_user_plan`): активная подписка (`status = 'active'`, уже началась, не закончилась) с
наивысшим `rank`; при равных побеждает та, что заканчивается позже (бессрочная выше всех), затем более новая. Нет активных —
`free`. **Значения фич** (`billing.v_user_features`): значения тарифа пользователя, поверх них действующие (не истёкшие)
исключения. Строка есть для **каждой** фичи: если тариф её не описывает и исключения нет, `enabled = false`.

### Правило: view только с фильтром по `user_id`

> Оба view (`v_user_plan`, `v_user_features`) всегда читаем с `WHERE user_id = $1`. Без фильтра они перебирают всех
> пользователей (и все фичи на каждого).

С фильтром Postgres проталкивает его вниз (проверено `EXPLAIN` на 20 000 пользователей и автоматическим тестом
`views_push_user_id_filter_down`):

```text
-- select * from billing.v_user_plan where user_id = 12340
Nested Loop Left Join
  ->  Index Only Scan using users_pkey on users u
        Index Cond: (id = 12340)
  ->  Limit
        ->  Sort  (Sort Key: p.rank DESC, s.ends_at DESC, s.id DESC)
              ->  Index Scan using subscriptions_user_status_idx on subscriptions s
                    Index Cond: ((user_id = u.id) AND (status = 'active'::text))
```

Без фильтра то же view начинается с `Seq Scan on users u` — полный перебор. Для `v_user_features` фильтр доходит до
`users_pkey`, `subscriptions_user_status_idx` и `user_feature_overrides_pkey`; перебор по `features` и `plan_features`
допустим, это маленькие справочники (десятки строк).

## Каталог и поиск

`catalog.titles` — канонический тайтл системы; его `id` стабилен, на него ссылается дневник. Соответствие внешним источникам — таблица `catalog.title_external_ids` (подробнее — «Миграция 0010»); `titles.shikimori_id` остаётся уникальным по `(media_type, shikimori_id)` там, где заполнен, но может быть пустым. `is_adult` исключается из поиска и каталога, `is_hidden` — ручное
скрытие админом; сами тайтлы физически не удаляются, пока на них ссылаются записи пользователей.

Нечёткий поиск по названиям идёт по `catalog.title_names` (основное, оригинальное, синонимы) через GIN-индекс
`title_names_name_trgm_idx` по `lower(name)`. Запрос обязан быть в форме `lower(name) % lower($1)`, иначе индекс не работает:

```sql
select t.id, similarity(lower(n.name), lower($1)) as sim
from catalog.title_names n
join catalog.titles t on t.id = n.title_id
where lower(n.name) % lower($1) and not t.is_adult and not t.is_hidden
order by sim desc
limit 10;
```

Порог схожести — `pg_trgm.similarity_threshold` (по умолчанию 0,3). Тест `trigram_search_finds_typos_and_uses_index`
проверяет и поиск с опечаткой («Атака титонов» → «Атака титанов»), и использование индекса на 60 000 названий.

## Как добавить бота

1. Новая схема `<bot>` и новая миграция (`api/migrations/<версия>_<bot>.sql`, следующий номер по порядку).
2. Все пользовательские таблицы: `user_id bigint not null references hub.users(id) on delete cascade`.
3. Ссылки на каталог: `on delete restrict`. Внешних ключей между схемами ботов нет; обмен данными через `hub.outbox` или API.
4. Строка в `hub.bots` (её миграцию создаёт `make new-bot`; `visible = true` — бот для людей, иначе он скрыт), ключи в `billing.features` (`'<bot>.<фича>'`, `bot_code` = код бота), значения в `billing.plan_features`:
   всё в той же миграции (пример — `0006_seed.sql`).
5. Новый способ входа: расширить CHECK у `hub.identities.provider` (`drop constraint identities_provider_check`, затем
   `add constraint` с новым списком).
6. События, нужные другим сервисам, пишутся в `hub.outbox` в той же транзакции, что и изменение данных.

Дополнительно по соглашениям: индексы на колонки внешних ключей (иначе каскадное удаление и RESTRICT-проверки перебирают
таблицу), `updated_at` и триггер `hub.touch_updated_at()` у изменяемых таблиц, миграция идемпотентна
(`if not exists`, `on conflict do nothing`).

## Соглашения

* Первичные ключи — `bigint generated always as identity`. Исключение: `diary.import_jobs.id` — `uuid`, потому что отдаётся наружу.
* Статусы и типы — `text` с именованным `CHECK`, **не** `enum`: проще менять миграциями (`drop constraint` + `add constraint`).
* Все времена — `timestamptz`. Исключение: `hub.user_settings.digest_time`, `quiet_from`, `quiet_to` — это время суток в часовом
  поясе пользователя (`users.timezone`), поэтому `time`.
* У изменяемых таблиц есть `updated_at` и общий триггер `hub.touch_updated_at()` (`users`, `identities`, `user_settings`,
  `billing.subscriptions`, `catalog.titles`, `diary.entries`, `diary.settings`, `diary.import_jobs`).
* Миграции идемпотентны на пустой базе и при повторном прогоне; откатов нет.
* Секретов и токенов в базе нет.

### `hub.ensure_user`

Атомарно находит или создаёт пользователя по identity, создаёт `user_settings` для нового. Параллельные первые заходы одного
человека сериализуются advisory-блокировкой на `(provider, external_id)`: остаётся один `users` и одна `identity`, «осиротевших»
`users` без `identity` не бывает. `username`: `NULL` означает «не менять», непустое значение обновляет; `display_name` — только
при создании. Блокировка держится до конца транзакции вызывающего, поэтому **вызывать `ensure_user` надо в отдельной короткой транзакции**
(autocommit), а не внутри длинной: иначе параллельные запросы того же человека будут ждать. Тесты гонки проверены мутацией: без блокировки
они падают. Нагрузка (`pgbench`, 32 клиента): около 30 тыс. вызовов/с для существующих пользователей, около 7 тыс. для новых.

### `hub.outbox`: как читать

Идентификатор выдаётся при вставке, а транзакции коммитятся в другом порядке, поэтому воркер **не должен** читать «id больше последнего
виденного»: он пропустит событие, закоммиченное позже. Правильно: `select ... from hub.outbox where published_at is null order by id
for update skip locked limit N`, затем `update ... set published_at = now()`.

## Миграция 0008: hub-домен

Минимум схемы под hub-домен API ([`docs/hub-design.md`](../docs/hub-design.md)); правила по-прежнему живут в Rust. Применённые миграции
не правим — всё ниже добавлено новой миграцией.

| Что | Зачем |
|---|---|
| `hub.bots.username` (+ `CHECK` формата) | Telegram username бота: бот сообщает его сам (`PUT /v1/bots/self`), по нему строятся ссылки `https://t.me/<username>`. Бот `hub` добавлен в реестр |
| `billing.features.period` (`none`/`day`/`month`) | как сбрасывается счётчик лимита; колонка добавлена в `v_user_features` (в конец) |
| `billing.current_period_start(period, tz)` | начало периода счётчика в часовом поясе пользователя (арифметика, не правило лимита) |
| `billing.renewal_grace()` = 1 час | запас для автопродляемых подписок: платёж продления может прийти позже `ends_at`. Одно значение для `v_user_plan` и воркера истечения; менять новой миграцией |
| `v_user_plan`: колонки `plan_ends_at`, `subscription_id`, `auto_renew`, `source` | в конец, прежние не менялись. Доступ автопродляемой подписки держится ещё `renewal_grace()` |
| уникальный индекс `subscriptions_one_auto_renew_per_plan` | две гонящиеся оплаты не создадут две активные автопродляемые подписки на один тариф |
| уникальный индекс `subscriptions_referral_once` | награда за приглашение выдаётся один раз (ключ — `provider_subscription_id = 'referral:<id>'`) |
| индекс `outbox_published_at_idx` | очистка опубликованных записей outbox |
| `hub.emit_event(topic, user_id, data)` | единый конверт события в `hub.outbox`: `id` (uuid, по нему дедуплицируют), `v`, `topic`, `ts`, `user_id`, `data` |
| `hub.ensure_user_ex(...)` | находит или создаёт пользователя; реферальный код учитывается **только** в ветке создания (в той же блокировке), пишет `user.created` и `referral.attributed`. `hub.ensure_user` оставлена как обёртка с прежней сигнатурой |

Проверено в `api/tests/it/db.rs`: идемпотентность каждого файла миграций на чистой базе, реферал только при создании пользователя,
конверт `emit_event`, доступ автопродляемой подписки в льготный период, начало периода в часовом поясе пользователя,
уникальные индексы (двойное автопродление и двойная награда).

## Миграция 0009: модуль «Дневник»

Минимум под [`docs/diary-design.md`](../docs/diary-design.md); правила остаются в Rust.

| Что | Зачем |
|---|---|
| `catalog.titles.members` | популярность (число пользователей Shikimori со списком) для ранжирования поиска |
| индекс `titles_unsynced_idx` (`where synced_at is null`) | очередь тайтлов без деталей для воркера |
| `catalog.title_names.name_norm` (generated: `lower` + `ё→е`) и GIN-индекс триграмм по ней | поиск устойчив к регистру и `ё/е`; запрос нормализуется той же функцией в Rust |
| `catalog.sync_state (key, value jsonb)` | курсор обхода популярного каталога, переживает перезапуск воркера |
| индекс `events_user_title_created_idx` на `diary.events` | статистика «за год» |
| `diary.import_jobs`: `skipped_adult`, `over_limit`, `list_loaded`, `locked_until`, `attempts` | честные счётчики отчёта, аренда задачи воркером, возобновление |
| уникальный индекс `import_jobs_one_active_per_user` (`where status in ('queued','running')`) | не больше одной активной задачи импорта на пользователя (и на уровне БД) |
| `diary.import_items (job_id, shikimori_id, status, progress, rating, note, state)` | снимок списка пользователя: обработка пачками и возобновление без дублей |

**Видимость тайтлов.** `media_type`, `is_adult`, `is_hidden` и `synced_at is not null` вместе определяют, виден ли тайтл; этот предикат (`visible!` в Rust) обязан стоять во всех запросах
каталога, дневника, статистики и импорта. Тайтл без деталей (`synced_at is null`) невидим, пока воркер не проверил рейтинг и жанры.

**Лимит записей.** `billing.usage_counters` (`diary.max_entries`, период `none`) меняется в той же транзакции, что `diary.entries`: создание и импорт тратят, удаление
освобождает. После любой серии операций счётчик равен числу записей пользователя (проверено тестами).

## Миграция 0010: каталог не зависит от источника

Основание — [`docs/catalog-providers-design.md`](../docs/catalog-providers-design.md). `catalog.titles.id` и все внешние ключи на него не изменились.

| Что | Зачем |
|---|---|
| `catalog.providers (code, name)` | реестр известных источников (`shikimori`, `anilist`, `mal`, `anilibria`); на него ссылаются внешние ключи, включение источника — в конфигурации |
| `catalog.title_external_ids` | сопоставление: уникально `(provider, media_type, external_id)` и `(title_id, provider)`; `origin`: `provider`, `crossref`, `manual`, `legacy`; `url` — ссылка на страницу у провайдера |
| `catalog.source_records` | последняя **нормализованная** запись каждого провайдера (jsonb) — из неё итоговый тайтл пересобирается без сети; сырых ответов, потоковых ссылок и торрентов нет |
| `catalog.titles.field_sources`, `merged_at` | происхождение полей и время слияния; `shikimori_id` стал nullable |
| `catalog.schedule_events` | события выхода: `air_jp` (эфир в Японии), `dub_ru` (русская озвучка), `sub_ru` (задел); уникально `(title_id, provider, kind, episode)` |
| `catalog.quarantine` | неопознанное и спорное: `unknown_entity`, `ambiguous_match`, `id_conflict`, `parse_error`; одна открытая запись на `(provider, external_id, kind)` |
| `catalog.match_overrides` | ручное закрепление `pin` и разрыв `block` |
| `catalog.genres.code`, `catalog.genre_aliases` | канонические жанры (английский слаг) и соответствие жанров источников; `genres.shikimori_id` nullable |
| `catalog.title_names.provider` | кто дал название |
| `diary.import_items.external_id`, `diary.import_jobs.source → catalog.providers` | импорт не привязан к Shikimori; `CHECK (source in ('shikimori','mal'))` заменён внешним ключом |

**Перенос данных.** `title_external_ids` строится из `shikimori_id`, `mal_id`, `anilist_id` (`origin = 'legacy'`; при дубле `mal_id` второе соответствие пропускается без ошибки);
`source_records` для Shikimori синтезируются из текущих значений (тайтлы с `synced_at`), поэтому уже существующие тайтлы сразу пересобираются; у жанров появляются `code` и записи `genre_aliases` (дубль «Hentai» у Shikimori 12 и 59 указывает на один жанр);
`import_items.external_id` берётся из `shikimori_id`, первичный ключ пересоздаётся на `(job_id, external_id)`.

**Блокировки.** Долгие переносы (`insert … select`) идут первыми и читают `titles` без блокировок записи; изменения существующих таблиц (`ALTER`) вынесены в конец файла, поэтому блокировки держатся доли секунды.
Замер на 300 тыс. тайтлов (`cargo test --features db-tests --test it db::catalog_providers_migration_timing -- --ignored --nocapture`): первый прогон ≈ 47 с, повторный ≈ 19 с.

**Повторный прогон и восстановление.** Файл идемпотентен (проверено тестами `migrations_are_idempotent` и `catalog_providers_migration_keeps_ids_links_and_data`). При ошибке транзакция откатывается целиком, база остаётся в состоянии `0009`;
прежние столбцы `titles` не удалялись, поэтому прежний код продолжает работать. При неудаче уже применённой миграции — восстановление из ночного дампа (`backup`).

**Видимость и 18+** по-прежнему определяют `is_adult`, `is_hidden` и `synced_at is not null` (предикат `visible!`; с 25.12.2026 он пропускает только `media_type = 'anime'`, манга просит о себе явно); `is_adult` теперь считается при слиянии: тайтл скрыт, если за 18+ проголосовал любой источник (кроме AniLiberty: его флаг `R18_PLUS` не голос, `merge::adult_vote`).

## Решить до запуска

В seed (`0006_seed.sql`) помечены комментариями как **временные заглушки**:

| Что | Сейчас | Где |
|---|---|---|
| Лимит `diary.max_entries` на Free | 300 записей | `plan_features` |
| Лимит `diary.max_entries` на Pro | безлимит | `plan_features` |
| Цена Pro | 299 Stars | `plans.price_stars` |
| Период Pro | 30 дней | `plans.period_days` |
| Импорт `diary.import` на Free | открыт (решение владельца 25.12.2026, миграция 0089) | `plan_features` |

Прочие открытые вопросы:

* Период ожидания перед физическим удалением аккаунта и фоновая задача удаления.
* Пересчёт `subscriptions.status` в `expired` — сделан воркером (`jobs/expire.rs`, с льготным периодом для автопродления).
* Партиционирование или очистка `hub.audit_log`, `diary.events` при росте. Опубликованные строки `hub.outbox` воркер чистит сам
  (`OUTBOX_RETENTION_DAYS`).
