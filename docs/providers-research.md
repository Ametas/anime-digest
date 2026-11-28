# Источники метаданных каталога: исследование

Дата исследования: 27.11.2026. Метки: **V** — проверено по первоисточнику (цитата), **L** — проверено живым запросом из среды разработки с честным
`User-Agent: anime-hub-catalog/0.1`, **U** — не проверено (причина указана). Живые запросы делались единичными, ниже лимитов; ничего не обходилось.
Повторить проверку вручную можно целью `make providers-smoke` (см. `docs/catalog-providers-design.md`).

## Сводка

| | Shikimori | AniList | MyAnimeList | AniLiberty |
|---|---|---|---|---|
| Протокол | GraphQL (рекомендуется) + REST 1.0 | GraphQL | REST v2 | REST v1 (OpenAPI 3) |
| Базовый URL | `https://shikimori.io` (L) | `https://graphql.anilist.co` (L) | `https://api.myanimelist.net/v2` (V) | `https://anilibria.top/api/v1`, зеркало `https://aniliberty.top/api/v1` (V, L) |
| Публичные чтения | без токена, нужен `User-Agent` (L) | без токена (L) | заголовок `X-MAL-CLIENT-ID` (V) | без токена (L) |
| Лимит (документация) | 5 rps и 90 rpm (V) | 90 rpm, сейчас временно 30 rpm (V) | не опубликован (U) | не опубликован (U) |
| Лимит (по факту) | заголовков лимита нет (L), `ddos-guard` | `X-RateLimit-Limit: 30` (L) | не проверялось: нужен Client ID (U) | заголовков лимита нет (L) |
| Русские названия | да (`russian`) | нет (синонимы иногда содержат русские) (L) | нет (U) | да (`name.main` — русское) (L) |
| Флаг 18+ | `isCensored`, `rating=rx`, жанры (L, V) | `isAdult` (L) | `nsfw` white/gray/black, `rating` (V, U по значениям) | `age_rating.is_adult`, `R18_PLUS` (V, L) |
| Перекрёстные ID | `malId` (L) | `idMal` (L) | свои | `shikimori.id`, `mal.id` (V, L) |
| Расписание выхода | `nextEpisodeAt` (Япония) (L) | `airingSchedules`, `nextAiringEpisode` (Япония) (L) | `broadcast` — повторяющийся день недели и время JST, а не событие выхода (U): расписанием не считаем | `/anime/schedule/week`, `published_at` эпизода (русская озвучка) (V, L) |
| Публичные списки пользователей | да: `userRates(userId)`, REST `anime_rates` (L, V) | да: `MediaListCollection(userName)` без токена (L для запроса; L: «User not found» для несуществующего) | `GET /users/{name}/animelist` (V), требования к токену не подтверждены (U) | нет: коллекции только у авторизованного `me` (V) |
| Коммерческое использование | первоисточника нет (U) | только до $150 выручки в месяц (V) | **только с письменного разрешения** (V) | первоисточника нет (U) |
| Статус проекта | репозиторий архивирован владельцем 30.07.2025 (V) | действует, в «деградированном» режиме (V, L) | бета, лицензия 2019 (V) | действует; старый API v3 выключен, `api.anilibria.tv` отвечает 410 (L) |

## 1. Shikimori

**Первоисточники:** <https://shikimori.io/api/doc>, <https://shikimori.io/api/doc/1.0>, <https://shikimori.io/api/doc/1.0/animes/index.html>,
<https://shikimori.io/api/doc/1.0/users/anime_rates.html>, <https://github.com/shikimori/shikimori>.

* **Домены и доступ.** `shikimori.one` отвечает 301 на `shikimori.io` (V, L); `shikimori.me` на момент проверки отвечал 522 (L). API работает только по HTTPS
  («API works with `HTTPS` protocol only», V). Перед сайтом стоит `ddos-guard` (заголовок `server: ddos-guard`, L). Блокировки в РФ и зеркала в документации не описаны (U).
  Адрес конфигурируется (`SHIKIMORI_BASE_URL`).
* **Обязательное.** «Add your Oauth2 Application name to `User-Agent` requests header», «Your IP address may be banned if you use API without properly set `User-Agent` header»,
  «Don't mimic a browser» (V). Публичные чтения работают без OAuth (L).
* **Лимит.** «API access is limited by `5rps` and `90rpm`» (V). Поведение при превышении (429, `Retry-After`) в документации не описано (U); заголовков лимита ответ не содержит (L).
* **GraphQL.** «Prefer using `graphql` over `v2`/`v1` when it is possible» и «New anime/manga/character/person posters available only in `graphql` API» (V). Схема в
  документации не показана (страница `/api/doc/graphql` — только песочница), но интроспекция включена (L). Проверены: `animes(ids, search, status, order, page, limit ≤ 50, censored)`,
  поля `id malId name russian english japanese synonyms kind rating score status episodes episodesAired duration airedOn nextEpisodeAt isCensored poster genres description franchise related`
  (L). `franchise` — слаг франшизы, например `solo_leveling` (L). `malId` совпадает с `id` (id Shikimori для аниме равны id MyAnimeList), у записей без MAL-аналога id содержит префикс (U).
* **Пакеты.** `ids: "1,2,3"` до 50 за запрос; пагинация `page`/`limit` (V для REST «limit 50 maximum», L для GraphQL). Инкрементальной выдачи нет; свежесть обеспечивает обход онгоингов
  по популярности.
* **Списки пользователей.** REST `GET /api/users/:id/anime_rates` (`limit` ≤ 5000, `status`, `censored`) и ник → id: `GET /api/users/:nick?is_nickname=1` (V, L); GraphQL
  `userRates(userId, targetType, limit)` (L). Поведение закрытого списка в документации не описано (U).
* **Условия использования.** Страницы `/about/terms` и `/about/privacy` отвечают 404 (L, агент: V). Единственная формулировка об обходе: «**Please do not parse the main site**. Fetch all necessary
  data via API.» (V). Правил по коммерческому использованию, указанию источника, изображениям найти не удалось (U). Контакт из документации: `mail@shikimori.io`.
* **Надёжность.** Репозиторий `shikimori/shikimori` «archived by the owner on Jul 30, 2025», лицензия OSL-3.0 (V). Документация частично устарела (V: даты отключённых способов авторизации).
  Это главный риск зависимости от единственного источника.

## 2. AniList

**Первоисточники:** <https://docs.anilist.co/>, исходники документации <https://github.com/AniList/docs> (файлы `docs/guide/terms-of-use.md`, `rate-limiting.md`, `considerations.md`),
живой эндпоинт <https://graphql.anilist.co>.

* **Доступ.** Публичные запросы без токена и без обязательных заголовков (L). Эндпоинт за Cloudflare.
* **Лимит.** «The AniList API has a rate limit of 90 requests per minute.» При этом «The API is currently in a degraded state and is limited to **30 requests per minute**» (V).
  Живая проверка подтверждает фактический лимит: `x-ratelimit-limit: 30` (L), то есть заявленное 90 и фактическое 30 расходятся. При превышении: «you will recieve a 1 minute timeout», ответ 429 с
  `Retry-After`, `X-RateLimit-Limit`, `X-RateLimit-Remaining`, `X-RateLimit-Reset` и телом `{"errors":[{"message":"Too Many Requests.","status":429}]}` (V). Есть и «burst limiter» без числа (V).
  «We are not currently accepting requests for increased rate limits» (V). При тяжёлых сбоях: код 403 с GraphQL-ошибкой «temporarily disabled» (V).
* **Данные (L).** `Media(type: ANIME)`: `id`, `idMal`, `title{romaji english native}`, `synonyms` (бывают на разных языках, в том числе русские), `format`, `status`, `episodes`, `duration`, `isAdult`,
  `season`, `seasonYear`, `startDate`, `averageScore`, `genres`, `coverImage`, `description`, `nextAiringEpisode{episode airingAt}`, `externalLinks{site url}`. Русских названий отдельным полем нет.
  `airingSchedules(notYetAired, sort: TIME){ airingAt episode media{id idMal} }` отдаёт расписание выхода в Японии, `airingAt` — Unix-время (L).
* **Пакеты и пагинация.** `Page(perPage)` отдаёт не больше 50 (запрос `perPage: 80` вернул `pageInfo.perPage = 50`, L); `media(id_in: [...])` — пакет по id (L); `pageInfo{hasNextPage lastPage}`.
* **Списки.** `MediaListCollection(userName, type: ANIME)` без токена; несуществующий пользователь — 404 «User not found» (L). Закрытые списки требуют токена (U).
* **Условия использования** (`terms-of-use.md`, V):
  1. «Free for non-commercial usage.»
  2. «Using the AniList API as a backup or data storage service is strictly prohibited.»
  3. «**Hoarding** or mass collection of data from the AniList API is strictly prohibited.»
  5. «Use of the AniList API within competing, non-complementary services of the same nature is prohibited. This includes … anime and manga list or tracker services.»
  Коммерция: «may be used within commercial applications or services operating at less than $150 of revenue per month free of charge… greating than $150 of revenue per month will need to acquire a commercial license»
  (`contact@anilist.co`). Название: «UNOFFICIAL»/«for AniList», если в названии приложения есть «AniList».
  **Следствия для нас:** наш «Дневник» — трекер списков (п. 5); платная подписка (порог $150); массовый обход каталога запрещён (п. 3), допустимы запросы по требованию и точечное обогащение; хранение копии
  как «хранилища данных» (п. 2) требует осторожности — храним только то, что нужно для работы, и не выдаём AniList-данные как собственную базу.
* **Взрослый контент** (`considerations.md`, V): «Ecchi shows are not considered "adult" content on AniList»; «we cannot guarantee that our filtering will always be accurate»; рекомендуется доп. фильтрация.
* **Стабильность.** «we cannot guarantee that the API will always be available»; блокировка IP вручную при чрезмерных запросах (V); анонсы только в Discord (V). Блокировок для РФ не обнаружено (U).

## 3. MyAnimeList (официальный API v2)

**Первоисточники:** <https://myanimelist.net/apiconfig/references/api/v2> (Redoc, читается целиком), <https://myanimelist.net/apiconfig/references/authorization>,
<https://myanimelist.net/static/apiagreement.html> (API License and Developer Agreement, Last Modified: August 8, 2019), <https://myanimelist.net/about/terms_of_use>.

* **Доступ.** Базовый адрес `https://api.myanimelist.net/v2`. Для запросов без входа пользователя: «When user login is not required, the X-MAL-CLIENT-ID request header can be used to authenticate
  the client» (V). Client ID выдаётся по заявке («You must obtain a Client ID from the Company through the application and registration process», V). Я Client ID не получал, поэтому живых запросов к MAL нет (U).
* **Лимит.** Числа в документации нет (V: отсутствует). В ответах возможен «403 Forbidden — DoS detected» (V); в условиях сервиса запрещено слать «more request messages … than a human can reasonably produce» (V).
  Для клиента заложена консервативная настройка (1 rps, 20 rpm), лимит неподтверждённый (U).
* **Данные.** Эндпоинты: `GET /anime` (поиск `q`, `limit` ≤ 100, `offset`, `fields`), `GET /anime/{id}`, `GET /anime/ranking`, `GET /anime/season/{year}/{season}`, `GET /users/{user_name}/animelist`
  (V по оглавлению документации). По умолчанию возвращаются не все поля, нужные задаются `fields=` (V). Параметр `nsfw=true|false` управляет выдачей взрослого контента (V). Набор полей в
  Redoc-версии страницы не перечислен в доступном тексте; клиент использует поля из публичной схемы MAL (`alternative_titles`, `media_type`, `status`, `num_episodes`, `average_episode_duration`,
  `start_date`, `mean`, `genres`, `synopsis`, `main_picture`, `rating`, `nsfw`, `broadcast`, `popularity`), **они не проверены живым запросом** (U). Русских названий нет (U).
* **Пагинация.** `limit`/`offset`, `paging.next`. Пакета по списку id нет: одна запись — один запрос `GET /anime/{id}` (U).
* **Списки.** `GET /users/{user_name}/animelist` (V); доступность публичного списка по одному Client ID не подтверждена (U).
* **Лицензия** (API License and Developer Agreement, V):
  * 2(a): «use the API solely for your internal business purposes in developing Your Applications … You may not use the API for any other purpose without our prior written consent.»
  * 1(h): «Your Commercial Applications» — «applications that are for profit, revenue generating or otherwise commercial in nature, … include … **subscription or single-pay use model applications**,
    … applications with tiered user experiences based on financial transactions».
  * 3(a)(xiv): нельзя «generate, charge or earn any fees, profits, revenues or other funds … through Your Commercial Applications without the express authorization of the Company in writing».
  * 4(i): «will not engage in any data scraping, web scraping, web harvesting … will only obtain MyAnimeList Content directly through the API».
  * 3(a)(xii): нельзя «delete, translate, edit, modify or otherwise alter in any way any MyAnimeList Content» (агент, V); 3(e): удаление контента по запросу в течение 24 часов (агент, V).
  * Изображения в лицензии API не урегулированы; в Terms of Use контент и изображения компании защищены (агент, V): считаем, что хранить и отдавать их без разрешения нельзя.
  * Юрисдикция противоречива: Agreement — Калифорния, Terms of Use — Япония (агент, V).
  **Следствие: платный бот с локальной копией данных MAL нельзя запускать без письменного разрешения MAL.** Клиент реализован, но выключен по умолчанию.
* **Доступность.** Ограничения для РФ в прочитанных документах не найдены; есть общая оговорка об эмбарго и экспортных ограничениях (агент, V; юридический вопрос) (U).

## 4. AniLiberty (бывш. AniLibria)

**Первоисточники:** OpenAPI 3.0 `https://anilibria.top/storage/api/docs/v1?aniliberty-api-v1-docs.json` (L, 315 КБ; страница `https://anilibria.top/api/docs/v1` — Swagger UI), старый API v3
<https://github.com/anilibria/docs/blob/master/api_v3.md>.

* **Домены.** `anilibria.top` отвечает 302 на `aniliberty.top` (агент, V); API v1 отвечает на обоих (`/api/v1`, зеркало `https://aniliberty.top/api/v1`, V — `servers` в OpenAPI; L). Старый
  `api.anilibria.tv` (v3) отвечает **410 Gone** (L); v3 помечен «Выведено из эксплуатации» и «Крайне не рекомендуется использовать эту версию API» (V). Следовательно, v3 использовать нельзя.
* **Доступ.** Публичные чтения без токена (L: `/app/status`, `/anime/catalog/releases`, `/anime/releases/latest`, `/anime/schedule/week`, `/app/search/releases`). Обязательных заголовков нет. Перед сервисом Cloudflare.
* **Лимит.** В документации не найден (U); заголовков лимита в ответах нет (L). Заложена консервативная настройка (2 rps, 45 rpm worker).
* **Эндпоинты (V, OpenAPI):** каталог `GET|POST /anime/catalog/releases` (`page`, `limit`, `f[search]`, `f[types]`, `f[years]`, `f[publish_statuses]` …), пакет `GET /anime/releases/list?ids=…&aliases=…`,
  один релиз `GET /anime/releases/{idOrAlias}`, последние `GET /anime/releases/latest`, поиск `GET /app/search/releases?query=`, расписание `GET /anime/schedule/week` и `/anime/schedule/now`,
  франшизы `GET /anime/franchises…`, жанры, справочники. У большинства GET есть параметры `include` / `exclude` (выбор полей ответа): ими отсекаются эпизоды и потоковые ссылки.
* **Модель релиза (V, OpenAPI; L на живых ответах):** `id`, `alias`, `type{value: TV|ONA|WEB|OVA|OAD|MOVIE|DORAMA|SPECIAL}`, `year`, `season`, `name{main (русское), english, alternative}`,
  `description` (русское), `age_rating{value: R0_PLUS…R18_PLUS, label, is_adult}`, `is_ongoing` («Релиз в данный момент выходит в стране производства»), `is_in_production` («Релиз в работе / озвучивается»),
  `publish_day` (1–7), `episodes_total`, `average_duration_of_episode`, `poster`, **`shikimori{id,url,votes,rating}`, `mal{id,url,votes,rating}`** (перекрёстные ссылки), `is_blocked_by_geo`,
  `is_blocked_by_copyrights`, статистика добавлений в коллекции. Жанры — отдельный справочник.
* **Расписание.** `GET /anime/schedule/week` возвращает `releaseInSchedule{release, full_season_is_released, published_release_episode, next_release_episode_number}`;
  `published_release_episode.published_at` — «момент, когда эпизод впервые стал доступен зрителю» (V), то есть выход русской озвучки, а не японского эфира. `is_ongoing` относится к стране производства.
* **Потоковые ссылки и торренты (V, их мы не берём):** в модели эпизода `hls_480`, `hls_720`, `hls_1080`, `rutube_id`, `youtube_id`, `external_player` (у релиза), весь раздел `/anime/torrents*`
  (торренты, magnet, торрент-файлы, RSS). Эти поля не читаются клиентом и не сохраняются (см. дизайн).
* **Списки пользователей.** Только для авторизованного `/accounts/users/me/collections/*` и `/me/favorites/*`; публичных чужих списков нет (V). Импорт из AniLiberty невозможен.
* **Условия использования.** Страницу правил найти не удалось: `aniliberty.top` и страницы правил отвечали 403 агенту, а на прямой запрос видна только оболочка приложения (U). Ничего о коммерческом
  использовании, указании источника, изображениях и правообладателях не подтверждено. Старый API v3 содержал поля с потоковыми ссылками и торрентами, а проект раздаёт озвучку; юридический статус данных
  требует отдельной проверки владельцем. **До проверки клиент выключен по умолчанию.**
* **Надёжность.** Две версии API за короткое время (v3 отключён, v1 с зеркалом), смена доменов (`anilibria.tv` → `anilibria.top` → `aniliberty.top`). Блокировки в РФ не проверялись (U).

## 5. Что подтверждено живыми запросами

Сохранено в `api/tests/fixtures/providers/` (нормализованные образцы ответов): AniList `Page/media` (поиск «Solo Leveling»), AniList `airingSchedules`, AniLiberty `search/releases`,
`schedule/week`, `releases/latest`, Shikimori GraphQL `animes` (поиск, `ids`, `franchise`, `userRates`). Для MAL живых данных нет, фикстуры составлены по публичной схеме и помечены как непроверенные.

| Проверка | Результат |
|---|---|
| AniList: `x-ratelimit-limit` | 30 (заявлено 90) |
| AniList: максимум `perPage` | 50 (запрошено 80) |
| Shikimori: id аниме = id MAL | да (`52299` у `malId` и `id`) |
| Shikimori: `franchise` в списке поиска | да, у «Solo Leveling» `solo_leveling` у всех пяти тайтлов |
| AniLiberty: `shikimori.id`, `mal.id` в релизе | да (`52299` у «Поднятия уровня в одиночку») |
| AniLiberty: заголовки лимитов | нет |
| AniLiberty v3 `api.anilibria.tv` | 410 |
| Shikimori `shikimori.me` | 522 |

## 6. Выводы для архитектуры

1. **Перекрёстный ключ — id MyAnimeList.** Shikimori (`malId`), AniList (`idMal`) и AniLiberty (`mal.id`, `shikimori.id`) ссылаются друг на друга; id Shikimori для аниме равны id MAL. Сопоставление строится на перекрёстных id,
   названия используются только как подсказка для ручного разбора.
2. **Ни один источник не обязателен, и юридически чистых нет.** У Shikimori нет опубликованных условий и репозиторий архивирован; у MAL и AniList коммерческое применение требует разрешения; условия AniLiberty неизвестны.
   Поэтому: всё конфигурируется, включённым по умолчанию остаётся только Shikimori (как сейчас), остальные — по решению владельца.
3. **Лимиты отличаются на порядок** (AniList 30 rpm факт, Shikimori 90, остальные неизвестны) и меняются; лимиты, выключатель и приоритеты — в конфигурации.
4. **Расписание двух видов:** японский выход (AniList, Shikimori) и русская озвучка (AniLiberty `published_at`); хранить как разные виды событий.
5. **Потоковые ссылки и торренты** доступны только у AniLiberty; клиент запрашивает только метаданные (`include`), а нормализованная запись физически не содержит этих полей.
6. **Импорт списков** возможен у Shikimori, AniList и (при подтверждении) MAL; у AniLiberty нет.

## 7. Решения владельца (до включения источников)

Код готов работать с любым подмножеством источников, но включать их или нет — юридическое решение владельца, а не инженера. Пока оно не принято, включён только Shikimori
(как было до этой работы). Что нужно решить и сделать:

| Источник | Что нужно от владельца | Почему |
|---|---|---|
| **MyAnimeList** | письменное разрешение MAL на использование API (коммерческое применение запрещено без него), регистрация приложения и получение Client ID, затем `MAL_CLIENT_ID` в `.env` и `mal` в `CATALOG_PROVIDERS`; процесс удаления данных по требованию MAL в течение суток — `POST /v1/admin/catalog/providers/mal/purge` | условия API MAL (V); без Client ID клиент не стартует, так что включить случайно нельзя |
| **AniList** | решить, подходит ли проект под условия: бесплатно до $150 выручки в месяц, запрещены трекеры/клоны, нужна атрибуция; при платных подписках дневника вероятно нужна коммерческая лицензия | условия AniList (V); интерфейс в боте должен указывать «данные: AniList» там, где показываются его данные |
| **AniLiberty** | запросить условия использования у проекта (первоисточника нет); учесть, что их API отдаёт потоковые ссылки и торренты — мы их не запрашиваем и не храним, и в карточке их нет | условия неизвестны (U) |
| **Shikimori** | опубликованных условий нет, репозиторий архивирован; решить, принимается ли риск отключения; название приложения в `User-Agent` обязательно | (V, U) |

Если источник отозвал разрешение, выключить его в `CATALOG_PROVIDERS` и при необходимости выполнить `purge` — тайтлы и их id остаются, потому что на них ссылается дневник.
