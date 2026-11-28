#!/usr/bin/env bash
# Живой смоук источников каталога (ручной, в CI не входит): настоящие запросы к включённым источникам, отчёт в Markdown.
#   make providers-smoke                      — отчёт в stdout;
#   make providers-smoke OUT=docs/smoke.md    — заодно в файл.
# Нужен Redis для лимитера: REDIS_URL или временный контейнер (REDIS_IMAGE, по умолчанию как в compose). Базу не трогает.
# Источники и ключи — переменные окружения/.env, как у сервиса (CATALOG_PROVIDERS, MAL_CLIENT_ID, SMOKE_QUERY, SMOKE_USER_<P>).
# Перед запуском прочитайте условия использования включаемых источников (docs/providers-research.md): запросы настоящие.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [[ -f .env ]]; then
  # только имена, нужные смоуку; .env целиком не экспортируем (в нём секреты сервисов)
  while IFS='=' read -r key value; do
    case "$key" in
      CATALOG_PROVIDERS|CATALOG_USER_AGENT|SMOKE_*|MAL_CLIENT_ID|SHIKIMORI_*|ANILIST_*|MAL_*|ANILIBRIA_*|ANNICT_*|PROVIDER_*)
        [[ -n "${!key:-}" ]] || export "$key=$value" ;;
    esac
  done < <(grep -E '^[A-Z_]+=' .env || true)
fi

cleanup=()
trap 'for c in "${cleanup[@]:-}"; do [[ -n "$c" ]] && docker rm -f "$c" >/dev/null 2>&1; done; true' EXIT

if [[ -z "${REDIS_URL:-}" || "${REDIS_URL}" == *"@redis:"* ]]; then
  rimage="${REDIS_IMAGE:-redis:8-alpine}"
  rname="anime-smoke-redis-$$"
  docker run -d --rm --name "$rname" -p 127.0.0.1::6379 "$rimage" >/dev/null
  cleanup+=("$rname")
  for _ in $(seq 1 30); do docker exec "$rname" redis-cli ping 2>/dev/null | grep -q PONG && break; sleep 1; done
  export REDIS_URL="redis://127.0.0.1:$(docker port "$rname" 6379/tcp | head -n1 | sed 's/.*://')"
fi

run() { (cd api && cargo run -q --bin providers_smoke); }
if [[ -n "${OUT:-}" ]]; then
  { echo "<!-- сгенерировано \`make providers-smoke\` $(date -u +%Y-%m-%dT%H:%MZ) -->"; run; } | tee "$OUT"
else
  run
fi
