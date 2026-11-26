#!/usr/bin/env bash
# Сквозная проверка поднятого стека (`make e2e`, после `make up`).
set -uo pipefail
cd "$(dirname "$0")/../.."

dc() { docker compose "$@"; }
fail=0
ok()  { echo "  ok   $*"; }
bad() { echo "  FAIL $*"; fail=1; }
check() { local desc=$1; shift; if "$@" >/dev/null 2>&1; then ok "$desc"; else bad "$desc"; fi; }
check_not() { local desc=$1; shift; if "$@" >/dev/null 2>&1; then bad "$desc"; else ok "$desc"; fi; }

bots=$(dc config --services | grep '^bot-' | sed 's/^bot-//' | sort)
[[ -n "$bots" ]] || { echo "нет ни одного бота в compose"; exit 1; }

echo "== 1. healthcheck всех сервисов"
while read -r svc health; do
  [[ "$health" == "healthy" ]] && ok "$svc healthy" || bad "$svc: '$health'"
done < <(dc ps --format '{{.Service}} {{.Health}}')

echo "== 2. API: /health и openapi.json (запросы изнутри сети core, из контейнера бота)"
first=$(echo "$bots" | head -n1)
check "GET /health" dc exec -T "bot-$first" wget -q -O - http://api:8080/health
check "GET /openapi.json содержит /v1/ping" sh -c "docker compose exec -T bot-$first wget -q -O - http://api:8080/openapi.json | grep -q '/v1/ping'"

echo "== 3. Авторизация и сеть бот → API"
for b in $bots; do
  check_not "$b: /v1/ping без токена отвергается" \
    dc exec -T "bot-$b" wget -q -O /dev/null --header 'X-Telegram-Id: 1' http://api:8080/v1/ping
  if dc exec -T "bot-$b" sh -c 'wget -q -O - --header "X-Service-Token: $SERVICE_TOKEN" --header "X-Telegram-Id: 1" http://api:8080/v1/ping' | grep -q "\"service\":\"$b\""; then
    ok "$b: /v1/ping с его токеном → pong (service=$b)"
  else
    bad "$b: /v1/ping с его токеном"
  fi
done

echo "== 4. Redis Streams: событие доходит до нужного бота"
for b in $bots; do
  resp=$(dc exec -T "bot-$b" sh -c "wget -q -O - --header 'Content-Type: application/json' --header \"X-Service-Token: \$SERVICE_TOKEN\" --post-data '{\"target\":\"$b\"}' http://api:8080/v1/events/test")
  id=$(printf '%s' "$resp" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
  if [[ -z "$id" ]]; then bad "$b: событие не опубликовано ($resp)"; continue; fi
  got=""
  for _ in $(seq 1 20); do
    if dc logs "bot-$b" 2>&1 | grep '"event received"' | grep -q "\"id\":\"$id\""; then got=1; break; fi
    sleep 1
  done
  [[ -n "$got" ]] && ok "$b получил событие $id" || bad "$b не получил событие $id"
  for other in $bots; do
    [[ "$other" == "$b" ]] && continue
    if dc logs "bot-$other" 2>&1 | grep '"event received"' | grep -q "\"id\":\"$id\""; then
      bad "$other обработал чужое событие $id"
    fi
  done
done

echo "== 5. Изоляция"
# Опубликованные порты — только у proxy (в этом прогоне его может не быть).
for svc in $(dc ps --format '{{.Service}}'); do
  [[ "$svc" == "proxy" ]] && continue
  cid=$(dc ps -q "$svc")
  bindings=$(docker inspect --format '{{json .HostConfig.PortBindings}}' "$cid")
  if [[ "$bindings" == "{}" || "$bindings" == "null" ]]; then ok "$svc: порты не опубликованы"; else bad "$svc: опубликованы порты $bindings"; fi
done
check_not "postgres недоступен с хоста (127.0.0.1:5432)" bash -c 'exec 3<>/dev/tcp/127.0.0.1/5432'
check_not "redis недоступен с хоста (127.0.0.1:6379)" bash -c 'exec 3<>/dev/tcp/127.0.0.1/6379'
for b in $bots; do
  check_not "$b: нет DATABASE_URL" sh -c "docker compose exec -T bot-$b env | grep -q DATABASE_URL"
done

echo
if [[ $fail -eq 0 ]]; then echo "E2E: всё зелёное"; else echo "E2E: есть ошибки"; fi
exit $fail
