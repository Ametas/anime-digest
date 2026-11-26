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

# Вызов API из контейнера бота его же токеном. Печатает HTTP-статус (busybox wget -S пишет заголовки в stderr).
# api_status <бот> <путь> [-- <доп. аргументы wget>...]; метод POST, если есть --post-data.
api_status() {
  local b=$1 path=$2; shift 2
  dc exec -T "bot-$b" sh -c "wget -S -q -O /dev/null --header \"X-Service-Token: \$SERVICE_TOKEN\" $* http://api:8080$path 2>&1" \
    | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1
}
api_body() {
  local b=$1 path=$2; shift 2
  dc exec -T "bot-$b" sh -c "wget -q -O - --header \"X-Service-Token: \$SERVICE_TOKEN\" $* http://api:8080$path" 2>/dev/null
}
expect_status() { # <описание> <ожидаемый> <фактический>
  [[ "$3" == "$2" ]] && ok "$1 → $2" || bad "$1: ожидали $2, получили '$3'"
}

echo "== 3. Авторизация, права и сеть бот → API"
for b in $bots; do
  check_not "$b: /v1/ping без токена отвергается" \
    dc exec -T "bot-$b" wget -q -O /dev/null http://api:8080/v1/ping
  if api_body "$b" /v1/ping | grep -q "\"service\":\"$b\""; then
    ok "$b: /v1/ping с его токеном → pong (service=$b), пользователь не нужен"
  else
    bad "$b: /v1/ping с его токеном"
  fi
  # Платёжные эндпоинты закрыты для всех, кроме хаба (scope payments).
  st=$(api_status "$b" /v1/payments/subscription "--header 'X-On-Behalf-Of: 999000001'")
  if [[ "$b" == "hub" ]]; then
    [[ "$st" != "401" && "$st" != "403" ]] && ok "hub: платёжный эндпоинт доступен (статус $st)" || bad "hub: платёжный эндпоинт закрыт ($st)"
  else
    expect_status "$b: платёжный эндпоинт закрыт" 403 "$st"
  fi
  expect_status "$b: админ-эндпоинт закрыт для токена бота" 403 \
    "$(api_status "$b" /v1/admin/users/999000001 "--header 'X-On-Behalf-Of: 1'")"
done

echo "== 3b. Пользовательский контур хаба (от имени пользователя)"
uid=999000001 # зарезервированный тестовый id; make reset после прогона
first=$(echo "$bots" | head -n1)
expect_status "/v1/me без X-On-Behalf-Of" 400 "$(api_status "$first" /v1/me)"
me=$(api_body "$first" /v1/me "--header 'X-On-Behalf-Of: $uid'")
if printf '%s' "$me" | grep -q '"user_id"'; then ok "/v1/me создаёт пользователя на первом вызове"; else bad "/v1/me: $me"; fi
ent=$(api_body "$first" /v1/me/entitlements "--header 'X-On-Behalf-Of: $uid'")
if printf '%s' "$ent" | grep -q '"code":"free"'; then ok "новый пользователь на тарифе free"; else bad "entitlements: $ent"; fi
if api_body "$first" /v1/bots "--header 'X-On-Behalf-Of: $uid'" | grep -q '"code":"hub"'; then ok "бот hub есть в реестре"; else bad "в реестре нет hub"; fi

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

echo "== 4b. Outbox → Redis Streams: выдача подписки администратором публикуется воркером"
admin_token=$(grep -E '^ADMIN_TOKEN_OPS=' .env | head -n1 | cut -d= -f2-)
if [[ -z "$admin_token" ]]; then
  bad "ADMIN_TOKEN_OPS не задан в .env — проверить админ-контур нельзя"
else
  resp=$(dc exec -T bot-hub wget -q -O - --header "X-Service-Token: $admin_token" --header 'Content-Type: application/json' \
    --post-data '{"plan_code":"pro","days":1,"reason":"e2e"}' "http://api:8080/v1/admin/users/$uid/subscriptions" 2>&1)
  if printf '%s' "$resp" | grep -q '"plan_code":"pro"'; then ok "admin: подписка выдана"; else bad "admin: выдача не удалась ($resp)"; fi
  got=""
  for _ in $(seq 1 20); do
    if dc exec -T redis redis-cli XREVRANGE events.billing + - COUNT 50 | grep -q "subscription.activated"; then got=1; break; fi
    sleep 1
  done
  [[ -n "$got" ]] && ok "событие subscription.activated появилось в стриме events.billing" || bad "в events.billing нет subscription.activated"
  dc exec -T redis redis-cli XREVRANGE events.hub + - COUNT 50 | grep -q "user.created" \
    && ok "в events.hub есть user.created" || bad "в events.hub нет user.created"
  ent=$(api_body "$first" /v1/me/entitlements "--header 'X-On-Behalf-Of: $uid'")
  if printf '%s' "$ent" | grep -q '"code":"pro"'; then ok "после выдачи пользователь на тарифе pro"; else bad "тариф не изменился: $ent"; fi
fi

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
