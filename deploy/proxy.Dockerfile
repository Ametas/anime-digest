# Edge-прокси со статикой сайта и админки: сборка веба (pnpm, lockfile не меняется) и Caddy поверх.
# Контекст сборки — корень репозитория. Админские файлы лежат отдельно (/srv/admin) и отдаются под /admin/ только после шлюза
# Caddy (`admin_gate`, проверка админской сессии): обычный пользователь код админки не получает (docs/web-design.md, §6.3).

FROM node:22-alpine AS speech
WORKDIR /repo/web
COPY asr/licenses /repo/asr/licenses
COPY asr/models /repo/asr/models
COPY web/scripts/speech-assets.mjs scripts/
COPY web/apps/site/src/features/speech/package-manifest.json apps/site/src/features/speech/
RUN node scripts/speech-assets.mjs /out

FROM node:22-alpine AS web
RUN corepack enable
# Раскладка как в репозитории (/repo/web, /repo/libs): сайт берёт контуры маскотов из общей библиотеки по относительному пути.
WORKDIR /repo/web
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
COPY libs/go/mascots/*.webp libs/go/mascots/*.json /repo/libs/go/mascots/
COPY libs/go/mascots/poses/*.webp /repo/libs/go/mascots/poses/
# Сайт: сборка падает, если в нём нашёлся админский код (bundle-guard).
RUN pnpm --filter @anime-hub/site build && node scripts/bundle-guard.mjs apps/site/dist && node scripts/lazy-guard.mjs apps/site/dist
# Админка: собирается с базой /admin/, поэтому её ресурсы лежат под этим путём.
RUN pnpm --filter @anime-hub/admin build && node scripts/dist-guard.mjs apps/site/dist apps/admin/dist
# Brotli заранее (`precompressed` в Caddyfile): меньше трафика, и сервер не сжимает одни и те же файлы на каждый запрос.
RUN node scripts/precompress.mjs apps/site/dist apps/admin/dist

FROM caddy:2-alpine
COPY --from=web /repo/web/apps/site/dist /srv/site
COPY --from=web /repo/web/apps/admin/dist /srv/admin
COPY --from=speech /out/speech /srv/site/speech
COPY deploy/Caddyfile /etc/caddy/Caddyfile
