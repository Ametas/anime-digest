# .skills — внешние скиллы для агента

Здесь лежат скиллы сторонних авторов, скопированные как есть (файлы не правились, кроме отмеченного ниже).
У каждого пакета рядом лежит его лицензия. Это **справочные материалы**: Claude Code сам эту папку не читает.
Чтобы скилл заработал как скилл, его каталог нужно положить в `.claude/skills/<имя>/`
(например, `cp -r .skills/animation-emil-kowalski/animate .claude/skills/`). Подключайте только то, что нужно
задаче, иначе описания скиллов займут контекст.

Перед копированием содержимое проверено так: ключевые SKILL.md прочитаны целиком (`animate`, `microservices-patterns`, `architecture-patterns`, `modern-web-guidance`; у ADR — начало),
всё остальное просканировано автоматически на команды, сетевые вызовы и попытки перенаправить агента. Подозрительного не найдено,
но все файлы построчно не читались. Исполняемые файлы не вендорились: только `.md`, лицензии и `llms.txt`.

## Пакеты

| Папка | Источник | Версия | Лицензия | Зачем |
|---|---|---|---|---|
| `modern-web-guidance/` | плагин Modern Web Guidance (Google Chrome), [GoogleChrome/modern-web-guidance-src](https://github.com/GoogleChrome/modern-web-guidance-src) | 0.0.194 | Apache-2.0 | актуальные практики HTML/CSS/JS; 187 гайдов в `guides/`, среди них анимации (`motion`, View Transitions, scroll-driven) |
| `animation-emil-kowalski/` | [emilkowalski/skills](https://github.com/emilkowalski/skills) | `64eb3de` (2026-11-15) | MIT | принципы анимации в вебе, не привязаны к библиотеке: когда анимировать, кривые, длительности, reduced motion, аудит |
| `animation-gsap/` | [greensock/gsap-skills](https://github.com/greensock/gsap-skills) (официальные скиллы GSAP) | `aed9cfd` (2026-04-21) | MIT | если на сайте понадобится GSAP: core, timeline, ScrollTrigger, plugins, React, performance |
| `architecture-community/` | [sickn33/agentic-awesome-skills](https://github.com/sickn33/agentic-awesome-skills) | `560a2b0` | MIT (код), CC BY 4.0 (тексты) | архитектура сервисов: ADR, паттерны (Clean/Hexagonal/DDD), микросервисы, дизайн API |

### Что в пакетах

* **modern-web-guidance**: скиллы `modern-web-guidance` и `chrome-extensions`.
* **animation-emil-kowalski**: `animate` (написать анимацию), `review-animations` (проверить), `improve-animations` (аудит кодовой базы),
  `find-animation-opportunities`, `choreograph`, `animation-performance`, `animation-vocabulary`, `pick-ui-library` (на него ссылается `animate`).
  Остальные скиллы репозитория (gestures, swift, expo и др.) не копировались.
* **animation-gsap**: все 8 скиллов (`gsap-core`, `-timeline`, `-scrolltrigger`, `-plugins`, `-utils`, `-react`, `-frameworks`, `-performance`).
* **architecture-community**: `architecture-decision-records`, `architecture-patterns`, `microservices-patterns`, `api-design-principles`.

## Оговорки

* **modern-web-guidance запускает `npx -y modern-web-guidance@latest`** (так написано в его SKILL.md) — это незакреплённый код из сети.
  Гайды лежат здесь же, поэтому их можно читать напрямую из `modern-web-guidance/modern-web-guidance/guides/`. Если решите использовать `npx`,
  закрепите версию, а не `@latest`.
* **architecture-community — самый слабый пакет.** Это тонкие общие чек-листы из агрегатора на ~3000 скиллов, примеры в основном на Python.
  Реально полезен `architecture-decision-records` (подходит к нашим решениям в `.claude/SPECS.md`, раздел 7). `microservices-patterns` честно
  предупреждает, что маленькой системе хватит модульного монолита — для текущего масштаба проекта это так и есть.
* В `architecture-community/api-design-principles/resources/implementation-playbook.md` (строка 511) ссылка на `assets/rest-api-template.py`
  помечена как не включённая; сам файл не копировался. Это единственная правка вендорных файлов.
* Для нашего контракта (OpenAPI из Rust, `make gen`) советы по дизайну API применяйте с поправкой на utoipa и axum: примеры в пакетах на FastAPI.

## Обновление

Скопировать заново из источника и обновить версии в таблице выше. Содержимое каждый раз читать перед добавлением.
