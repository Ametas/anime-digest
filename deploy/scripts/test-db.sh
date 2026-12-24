#!/usr/bin/env bash
# Интеграционные тесты с настоящими Postgres и Redis.
#   `make test-db` — схема БД (api/tests/it/db.rs);
#   `make test`    — TEST_MODE=all: все тесты Rust (в том числе API и worker) и Go (redisconsumer с настоящим Redis).
# Если заданы DATABASE_URL / TEST_REDIS_URL — используем их (так в CI). Иначе поднимаем временные контейнеры
# на случайных локальных портах и убираем их по выходу. Образы: PG_IMAGE (как в compose), REDIS_IMAGE.
set -euo pipefail
cd "$(dirname "$0")/../.."

cleanup=()
trap 'for c in "${cleanup[@]:-}"; do [[ -n "$c" ]] && docker rm -f "$c" >/dev/null 2>&1; done; true' EXIT

if [[ -z "${DATABASE_URL:-}" ]]; then
  image="${PG_IMAGE:-postgres:18-alpine}"
  name="anime-test-db-$$"
  # база одноразовая: сбрасывать каждую запись на диск незачем
  docker run -d --rm --name "$name" -e POSTGRES_PASSWORD=test -p 127.0.0.1::5432 "$image" -c fsync=off >/dev/null
  cleanup+=("$name")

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
  # Postgres одноразовый: миграции один раз в template1, базы тестов копируются из него (api/tests/template_db.rs)
  export TEST_DB_TEMPLATE=1
  echo "Postgres: $image на 127.0.0.1:${port}"
fi

# Redis нужен тестам API/worker (outbox → Streams, rate limit) и Go-тесту redisconsumer; схемным тестам — нет.
mode="${TEST_MODE:-db}"
if [[ "$mode" == "all" && -z "${TEST_REDIS_URL:-}" ]]; then
  rimage="${REDIS_IMAGE:-redis:8-alpine}"
  rname="anime-test-redis-$$"
  docker run -d --rm --name "$rname" -p 127.0.0.1::6379 "$rimage" >/dev/null
  cleanup+=("$rname")
  for _ in $(seq 1 30); do docker exec "$rname" redis-cli ping 2>/dev/null | grep -q PONG && break; sleep 1; done
  docker exec "$rname" redis-cli ping | grep -q PONG || { echo "Redis не поднялся"; exit 1; }
  rport="$(docker port "$rname" 6379/tcp | head -n1 | sed 's/.*://')"
  export TEST_REDIS_URL="redis://127.0.0.1:${rport}"
  echo "Redis: $rimage на 127.0.0.1:${rport}"
fi

# Тесты в основном ждут Postgres и заглушки, а не процессор: потоков не меньше восьми даже на четырёх ядрах (на 4 ядрах 105 → 79 с)
threads=$(nproc 2>/dev/null || echo 4); (( threads < 8 )) && threads=8
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-$threads}"
(cd api && cargo test --features db-tests --test template_db)
if [[ "$mode" == "db" ]]; then
  (cd api && cargo test --features db-tests --test it db:: "$@")
else
  (cd api && cargo test --features db-tests "$@")
  for m in libs/go bots/*/; do
    [[ -f "$m/go.mod" ]] || continue
    echo "go test $m"
    (cd "$m" && go test -race ./...) || exit 1
  done
fi
