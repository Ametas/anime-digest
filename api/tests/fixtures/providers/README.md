# Фикстуры провайдеров

Образцы ответов для контрактных тестов (`tests/providers.rs`). В CI реальной сети нет, тесты читают только эти файлы.

| Файл | Происхождение |
|---|---|
| `shikimori_*.json` | живые ответы Shikimori GraphQL/REST от 27.11.2026 (поиск «Solo Leveling», пакет по id, `userRates`, ник) |
| `anilist_*.json` | живые ответы AniList GraphQL от 27.11.2026 (поиск, `airingSchedules`) |
| `anilibria_*.json` | живые ответы AniLiberty API v1 от 27.11.2026; **поля `hls_*`, `rutube_id`, `youtube_id`, `external_player`, `preview` и всё про торренты вычищены** (проверяется тестом) |
| `anilibria_franchise.json` | живой ответ `GET /anime/franchises/release/9000` от 28.11.2026, сокращён до четырёх релизов (порядок элементов перемешан, чтобы тест проверял `sort_order`) и полей, которые мы читаем |
| `anilist_franchise_l*.json` | живые ответы AniList от 29.11.2026: три уровня обхода связей франшизы «Solo Leveling» (запрос `id_in` с `relations`) |
| `mal_related_*.json` | **составлены по документации MAL API v2** (`related_anime`), живой проверки нет (нужен Client ID) |
| `mal_*.json` | **составлены по публичной схеме MAL API v2, живой проверки не было** (нужен Client ID): набор полей и значения (`nsfw`, `media_type`, статусы) проверить `make providers-smoke` до включения источника |

Файлы можно перезаписать живыми ответами (`make providers-smoke` с `RECORD=1`), если источник изменил формат.

`annict_franchise.json` и `annict_works_series.json` — **живые ответы Annict от 28.11.2026**: GraphQL `searchWorks`/`seriesList` для работы 5056 («Youjo Senki», серия 444, шесть работ) и REST `GET /v1/works?filter_ids=…` для этих шести работ (токена в ответах нет). Они же показали, что поле ребра `node` у живого сервера даёт 500, а `item` работает.

`annict_works.json` — **составлен вручную по документации REST API v1** (`GET /v1/works`, поля `title`, `title_kana`, `title_en`, `media`, `released_on`, `mal_anime_id`,
`episodes_count`, `watchers_count`, `no_episodes`; <https://wikino.app/s/annict/pages/364>), а не записан с живого ответа: токен Annict у владельца ещё не получен.
Идентификаторы MAL подобраны так, чтобы пересекаться с фикстурой Shikimori (52299, 59841); 9002 без id MAL, 9003 — id, которого у Shikimori нет.

