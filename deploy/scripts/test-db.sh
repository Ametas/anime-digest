#!/usr/bin/env bash
# Тесты схемы БД (api/tests/db.rs). `make test-db`.
# Если задан DATABASE_URL — используем его (так в CI). Иначе поднимаем временный Postgres в Docker
# на случайном локальном порту и убираем его по выходу. Образ: PG_IMAGE (по умолчанию как в compose).
set -euo pipefail
cd "$(dirname "$0")/../.."

if [[ -z "${DATABASE_URL:-}" ]]; then
  image="${PG_IMAGE:-postgres:16-alpine}"
  name="anime-test-db-$$"
  docker run -d --rm --name "$name" -e POSTGRES_PASSWORD=test -p 127.0.0.1::5432 "$image" >/dev/null
  trap 'docker rm -f "$name" >/dev/null 2>&1 || true' EXIT

  # Первичная инициализация перезапускает сервер: ждём её конца, а не первого pg_isready.
  for _ in $(seq 1 60); do
    if docker logs "$name" 2>&1 | grep -q "PostgreSQL init process complete" && docker exec "$name" pg_isready -U postgres >/dev/null 2>&1; then
      break
    fi
    sleep 1
  done
  docker exec "$name" pg_isready -U postgres >/dev/null || { echo "Postgres не поднялся"; docker logs "$name" | tail -20; exit 1; }

  port="$(docker port "$name" 5432/tcp | head -n1 | sed 's/.*://')"
  export DATABASE_URL="postgres://postgres:test@127.0.0.1:${port}/postgres"
  echo "Postgres: $image на 127.0.0.1:${port}"
fi

cd api
cargo test --features db-tests --test db "$@"
