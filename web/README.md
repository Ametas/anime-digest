# Веб-клиент Anime Hub

Архитектура и обоснование — `docs/web-design.md`, правила — раздел «Веб (React)» в `CLAUDE.md`, задачи — `.claude/BACKLOG.md` (W0–W7).

## Команды (из корня репозитория)

| Команда | Что делает |
|---|---|
| `make web-install` | поставить зависимости (`pnpm install --frozen-lockfile`) |
| `make web-gen` | типы API из `contracts/openapi.yaml` (входит в `make gen`) |
| `make web-lint` | ESLint, stylelint, jscpd, типы (входит в `make lint`) |
| `make web-test` | тесты и `bundle-guard`-тест (входит в `make test`) |
| `make web-build` | сборка трёх приложений и проверка `bundle-guard` |
| `make web-dev` | dev-сервер сайта на `127.0.0.1:5173`, `/api` идёт на `127.0.0.1:8080` |

Витрина компонентов: `cd web/packages/ui && pnpm storybook` (порт 6006).

## Состав

- `apps/site` — сайт, `apps/admin` — админка (отдельный бандл и хост), `apps/admin-login` — страница входа админа. У сайта две точки входа: приложение (`index.html`) и страница входа (`login.html`) с собственным CSP ради виджета Telegram.
- `packages/ui` (дизайн-система), `domain` (чистая логика), `api` (типы и клиенты), `i18n`, `shell` (корень приложения), `config` (ESLint, stylelint, tsconfig).

Домены сайта и админки задаются только `SITE_ADDRESS` и `ADMIN_ADDRESS` в `.env`; запросы идут по относительному `/api`.
