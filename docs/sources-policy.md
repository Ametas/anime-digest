# Политика источников: что разрешено условиями

Дата проверки: 28.11.2026. Это не юридическое заключение, а сводка того, что написано в первоисточниках, с прицелом на конкретный сценарий: **живой поиск по запросам пользователей**, **хранение найденного, когда пользователь добавил тайтл в дневник**,
**краткий кеш** результатов, **показ данных в боте** (названия, описание, оценка, жанры), **изображения**, **атрибуция и названия**, **платный проект** (часть функций за Telegram Stars). Метки: **V** — цитата найдена по ссылке, **U** — не найдено или неясно (где искали — указано).
Общие вопросы (лимиты, протоколы) — в [`providers-research.md`](providers-research.md); как статусы работают в коде — [`multisource-search-design.md`](multisource-search-design.md).

## 1. Как читать статусы

| Статус | Значение | Даёт доступ |
|---|---|---|
| `confirmed` | условия прочитаны и разрешают наш сценарий | да |
| `owner_accepted` | **решение владельца**: явного разрешения в условиях нет (или самих условий нет), риск принят | да |
| `needs_permission` | условия требуют разрешения правообладателя или сценарий похож на запрещённый | нет |
| `forbidden` | прямо запрещено | нет |
| `unknown` | условия не найдены или не выяснены | нет |

`confirmed` и `owner_accepted` не равны: первый — прочитанный текст, второй — ответственность владельца. Источник без доступа не синхронизируется и недоступен пользователю (`<P>_STATUS` в конфиге; только для разработки: `CATALOG_ALLOW_UNCONFIRMED=true`).

## 2. Сводная таблица

| Источник | Что разрешено | Что запрещено или неясно | Требования (атрибуция, названия, лицензия) | Статус |
|---|---|---|---|---|
| **Shikimori** | Доступ через API без токена; лимит 5 запросов/с и 90/мин (V) | Условий использования нет: про поиск по запросам пользователей, хранение, кеш и изображения ничего не сказано (U). «Не парсить основной сайт, брать всё через API» (V) | В `User-Agent` — название OAuth-приложения (V). Атрибуции нет | `owner_accepted` |
| **AniList** | Бесплатно для некоммерческого использования; коммерческое — при выручке меньше $150 в месяц без отдельного разрешения (V) | «Использовать API как резервное хранилище запрещено», «накопление и массовый сбор данных запрещены» (V); «конкурирующие неприращивающие сервисы того же рода, включая списки и трекеры аниме, запрещены» — для всех данных, пользовательских и о тайтлах (V). Платный дневник-трекер под оба пункта подпадает вероятно; хранение при добавлении явно не разрешено (U) | Если «AniList» в названии приложения — приписать «UNOFFICIAL» или «for AniList» (V). Выше $150 в месяц нужна коммерческая лицензия | `needs_permission` |
| **MyAnimeList** | Использование API «только для внутренних нужд бизнеса» (V, по соглашению от 08.08.2019); атрибуция MAL как источника разрешена | Получать доход от приложения без письменного разрешения нельзя (V); хранить персональные данные нельзя; данные брать только через API; изображения: своих правил нет, на сайте они принадлежат MAL (V) | Можно указать MAL как источник, нельзя использовать знаки MAL в названии и логотипе приложения (V). Удалить или изменить данные в течение 24 часов по запросу MAL или пользователя (V). Нужен Client ID | `needs_permission` |
| **AniLiberty** | API v1 открыт, без токена; лимитов не публикуют (L) | Опубликованных условий нет (U: искали в репозитории документации и на сайте). API отдаёт потоковые ссылки и торренты, нам они не нужны и не запрашиваются; изображения и права на них не описаны | Нет | `unknown` |
| **Kitsu** | — | Опубликованных условий API не найдено (U: документация Apiary и GitHub; страницы kitsu.app недоступны, отвечали 403). Лицензия Apache-2.0 относится к коду сервера, не к данным (V) | Нет | `unknown` |
| **Annict** | Есть настоящие условия (V): «хранить и кешировать данные, нужные приложению» без ограничения срока и числа (ст. 7); использование **коммерческое и некоммерческое без отдельного разрешения, включая приложения с платными функциями** (ст. 3) | Нельзя: отдавать данные третьим лицам в виде набора, **перераспределять и изменять изображения**, показывать удалённое или скрытое пользователями (ст. 6, 10); коммерческое применение ИИ — только с разрешением (ст. 9). Хотлинк изображений не описан (U); Annict заявляет, что не вправе разрешать использование изображений | Атрибуция по желанию (ст. 13); название и логотип — только как указание источника. Токен: 600 запросов/мин, без токена 60/мин на IP; игнорирование `Retry-After` ведёт к блокировке | `confirmed` (но источник в коде не реализован; японская база без русских названий) |
| **Simkl** | Бесплатно для некоммерческого использования и для коммерческого при выручке меньше $150 в месяц (V); лимит 10 GET/с (V) | Каталог — «не бесплатный источник метаданных для трекера-конкурента, который не интегрирует Simkl» (V); условия сайта прочитать не удалось (403) | Обязательная атрибуция: ссылка на страницу тайтла у Simkl и видимая ссылка на simkl.com (V). Выше $150 в месяц — лицензия | `needs_permission` |

Дополнительные кандидаты: **AnimeAPI** (`nattadasu/animeApi`) — только сопоставление идентификаторов 22 баз, данные под ODbL, публичный экземпляр ограничен 30 запросами за 10 минут, условия исходных баз остаются своими: полезен для сопоставления в следующем задании про франшизы, не как источник метаданных.
**Jikan** (неофициальный скрейпер MAL) не рекомендуется: фактически действуют условия MAL, включая 24 часа на удаление.

## 3. Отдельно: прочитанный текст и решение владельца (Shikimori)

* **Прочитанный текст:** опубликованных условий использования нет (`/about/terms` отвечает 404, страницы документации API условий не содержат). Правил два: «не парсить сайт, брать данные через API» и «название приложения в `User-Agent`». Лимит — 5 запросов в секунду и 90 в минуту (V, <https://shikimori.io/api/doc>).
  Репозиторий архивирован 30.07.2025: сервис может измениться или закрыться.
* **Решение владельца:** риск принят (зафиксировано в постановке задачи от 28.11.2026). На основании этого Shikimori получает статус `owner_accepted`: он доступен для живого поиска, синхронизации и импорта, но это не подтверждение со стороны Shikimori.
  Если владелец решит иначе, достаточно `SHIKIMORI_STATUS=forbidden`: источник выключается без правки кода, данные источника можно удалить (`POST /v1/admin/catalog/providers/shikimori/purge`).

## 4. Требования к атрибуции и именованию (для владельца и слоя отображения)

Эти требования доводятся до слоя отображения **как данные** (`attribution` в ответах поиска и `GET /v1/catalog/sources`; настраивается `<P>_ATTRIBUTION_TEXT`/`_URL`). Как их оформить визуально, решает владелец.

1. **Shikimori:** название приложения в `User-Agent` (уже делается: `SHIKIMORI_APP_NAME`). Показывать атрибуцию условия не требуют.
2. **AniList (если будет разрешён):** не называть бота «AniList …» без «UNOFFICIAL»/«for AniList»; атрибуция текстом не требуется, но разумно отметить источник данных.
3. **MAL (если будет разрешён):** можно указывать «MyAnimeList» как источник; знаки MAL (название, логотип) не использовать в названии и логотипе бота; процесс удаления данных за 24 часа (есть `purge`).
4. **Simkl (если будет разрешён):** ссылка на страницу тайтла у Simkl и видимая ссылка на simkl.com обязательны.
5. **Annict (если будет подключён):** по желанию; не показывать то, что пользователь скрыл или удалил; изображения не изменять и не раздавать.
6. **AniLiberty, Kitsu:** требований нет, пока нет условий.

## 5. Изображения

* Своего хранилища и кеша изображений в проекте нет и не будет в этой работе: только адрес источника (хотлинк), если `<P>_IMAGES=hotlink`; `none` — адрес не отдаётся.
* Правила хотлинка не описаны ни у одного источника из проверенных, кроме Simkl (кеш по адресу и прокси рекомендуются) и Annict (перераспределять и изменять изображения нельзя). У MAL изображений в нашем клиенте нет по умолчанию.

## 6. Действия владельца

| # | Что сделать | Зачем |
|---|---|---|
| 1 | Подтвердить или отозвать `owner_accepted` для Shikimori; при желании написать на mail@shikimori.io (черновик ниже) | риск отключения, условий нет |
| 2 | **AniList:** решить, готов ли проект к лицензии (платный трекер вероятно «конкурирующий»); написать на contact@anilist.co | без этого AniList недоступен |
| 3 | **MAL:** получить письменное разрешение на коммерческое использование, зарегистрировать приложение (<https://myanimelist.net/apiconfig>), получить Client ID, положить в `MAL_CLIENT_ID` | без этого MAL недоступен |
| 4 | **AniLiberty:** запросить условия и разрешение (Telegram <https://t.me/AniLibria_Devs>); без этого недоступна и подписка на озвучку | единственный источник русской озвучки |
| 5 | **Simkl, Kitsu:** подключать только после ответа; сейчас не нужны | |
| 6 | После каждого разрешения выставить `<P>_STATUS=confirmed` (или `owner_accepted`) и добавить источник в `CATALOG_PROVIDERS` | включение без правки кода |
| 7 | Решить, нужна ли японская база Annict отдельным провайдером (условия самые понятные, но русских названий нет) | вне объёма этой работы |

## 7. Черновики обращений (английский)

**AniList** (contact@anilist.co):
> Hello, I run a small Telegram bot for tracking anime a user watches (a personal watch diary). Users search for titles through your public GraphQL API in real time; we do not mirror or bulk-collect your database. We store a title record only when a user explicitly adds that title to their personal diary, and we keep search results in a cache for a few minutes at most. Some diary features are paid (Telegram Stars). Could you tell us whether this use is allowed, whether it counts as a "competing list or tracker service", and which license would apply? We would credit AniList as the data source and never name the bot "AniList".

**MyAnimeList** (via the API contact on the application page):
> Hello, we are building a Telegram bot, a personal anime watch diary. Users search titles through the official API v2 in real time; we store a title record only when a user adds it to their diary, and we delete any content within 24 hours on request. Some features of the bot are paid. We would like written authorization to use the API in this commercial application. We would not use MyAnimeList marks in the bot's name or logo and would credit MyAnimeList as the source.

**AniLiberty** (Telegram @AniLibria_Devs):
> Hello! We run a Telegram anime diary bot. Could you share the terms of use of the API v1 (anilibria.top/api/v1)? We would like to search titles live on users' requests, show Russian titles and the release schedule of the Russian dub, and notify users when an episode is released. We never request or store stream or torrent links. Is this allowed, and is any attribution required? Do you publish rate limits?

**Shikimori** (mail@shikimori.io):
> Hello! We use the Shikimori API (GraphQL) with the application name in User-Agent, within 5 rps / 90 rpm, for a personal anime diary bot: live search on users' requests and storing a title only when a user adds it to their diary. As the API terms are not published, could you confirm this use is acceptable, and tell us if there is a planned shutdown or a preferred mirror/domain?

**Simkl** (support page):
> Hello! We run a Telegram anime diary bot. Is it acceptable to use the Simkl catalog API for live search and for storing a title when a user adds it to their diary if the bot does not offer Simkl login and sync? If not, what would you need us to do? We would credit Simkl and link every item to its Simkl page.
