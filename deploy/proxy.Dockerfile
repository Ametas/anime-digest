# Edge-прокси со статикой сайта и админки: сборка веба (pnpm, lockfile не меняется) и Caddy поверх.
# Контекст сборки — корень репозитория. Админские файлы лежат отдельно (/srv/admin) и отдаются под /admin/ только после шлюза
# Caddy (`admin_gate`, проверка админской сессии): обычный пользователь код админки не получает (docs/web-design.md, §6.3).

FROM node:22-alpine AS web
RUN corepack enable
WORKDIR /web
# Сначала манифесты: слой зависимостей не пересобирается, пока они не менялись.
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml web/.npmrc ./
COPY web/apps/site/package.json apps/site/
COPY web/apps/admin/package.json apps/admin/
COPY web/packages/ui/package.json packages/ui/
COPY web/packages/domain/package.json packages/domain/
COPY web/packages/api/package.json packages/api/
COPY web/packages/i18n/package.json packages/i18n/
COPY web/packages/shell/package.json packages/shell/
COPY web/packages/config/package.json packages/config/
RUN pnpm install --frozen-lockfile
COPY web/ .
# Сайт: сборка падает, если в нём нашёлся админский код (bundle-guard).
RUN pnpm --filter @anime-hub/site build && node scripts/bundle-guard.mjs apps/site/dist && node scripts/lazy-guard.mjs apps/site/dist
# Админка: собирается с базой /admin/, поэтому её ресурсы лежат под этим путём.
RUN pnpm --filter @anime-hub/admin build && node scripts/dist-guard.mjs apps/site/dist apps/admin/dist

FROM caddy:2-alpine
COPY --from=web /web/apps/site/dist /srv/site
COPY --from=web /web/apps/admin/dist /srv/admin
COPY deploy/Caddyfile /etc/caddy/Caddyfile
