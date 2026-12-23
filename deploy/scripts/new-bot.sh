#!/usr/bin/env bash
# Генератор ботов: `make new-bot name=<name> [visible=yes] [title="Название"]`.
# Копирует bots/_template в bots/<name>, подключает модуль в go.work, добавляет сервис в оба
# compose-файла, токен сервиса в окружение api, переменные в .env.example (и в .env, если он есть) и миграцию со строкой
# в реестре `hub.bots`. visible=yes — бот для людей: его показывают сайт и бот-хаб. По умолчанию бот служебный, скрыт.
set -euo pipefail
cd "$(dirname "$0")/../.."

name="${1:-}"
if [[ ! "$name" =~ ^[a-z][a-z0-9]{1,23}$ ]]; then
  echo "usage: make new-bot name=<name> [visible=yes] [title=Название]   (name: строчные латинские буквы и цифры, 2–24 символа, с буквы)" >&2
  exit 1
fi
case "${2:-no}" in
  yes) visible=true; shown="виден на сайте и в боте-хабе" ;;
  no) visible=false; shown="скрыт (служебный); бот для людей — visible=yes" ;;
  *) echo "visible: yes (показывать на сайте и в боте-хабе) или no (служебный бот)" >&2; exit 1 ;;
esac
title="${3:-$name}"
if [[ -e "bots/$name" ]]; then
  echo "bots/$name уже существует" >&2
  exit 1
fi
upper="$(printf '%s' "$name" | tr '[:lower:]' '[:upper:]')"

secret() { head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n'; }

# insert_before FILE MARKER SNIPPET_FILE — вставляет сниппет перед строкой с маркером.
insert_before() {
  awk -v marker="$2" -v snippet="$3" '
    index($0, marker) { while ((getline line < snippet) > 0) print line; close(snippet) }
    { print }
  ' "$1" > "$1.tmp" && mv "$1.tmp" "$1"
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# 1. Код бота из шаблона.
cp -r bots/_template "bots/$name"
sed -i "s#bots/_template#bots/$name#g" "bots/$name/go.mod"

# 2. go.work.
sed -i "s#^\t\./libs/go#\t./bots/$name\n\t./libs/go#" go.work

# 3. docker-compose.yml: сервис бота.
cat > "$tmp/bot.yml" <<EOF
  bot-$name:
    <<: *bot
    build: { context: ., dockerfile: bots/Dockerfile, args: { BOT: $name } }
    environment:
      <<: *bot-env
      BOT_NAME: $name
      BOT_TOKEN: \${BOT_${upper}_TOKEN:?set BOT_${upper}_TOKEN in .env}
      SERVICE_TOKEN: \${SERVICE_TOKEN_${upper}:?set SERVICE_TOKEN_${upper} in .env}

EOF
insert_before docker-compose.yml "# <<< bots" "$tmp/bot.yml"

# 4. docker-compose.dev.yml: hot reload.
cat > "$tmp/bot-dev.yml" <<EOF
  bot-$name:
    <<: *bot-dev
    environment:
      BOT_DIR: $name

EOF
insert_before docker-compose.dev.yml "# <<< bots" "$tmp/bot-dev.yml"

# 5. api должен знать токен бота.
cat > "$tmp/token.yml" <<EOF
      SERVICE_TOKEN_${upper}: \${SERVICE_TOKEN_${upper}:?set SERVICE_TOKEN_${upper} in .env}
EOF
insert_before docker-compose.yml "# <<< service-tokens" "$tmp/token.yml"

# 6. Переменные: в .env.example (CHANGE_ME) и в рабочий .env (готовый секрет).
cat >> .env.example <<EOF

# bot: $name
BOT_${upper}_TOKEN=0:replace-with-botfather-token
SERVICE_TOKEN_${upper}=CHANGE_ME
EOF
if [[ -f .env ]]; then
  cat >> .env <<EOF

# bot: $name
BOT_${upper}_TOKEN=0:replace-with-botfather-token
SERVICE_TOKEN_${upper}=$(secret)
EOF
  echo "переменные добавлены в .env"
else
  echo "нет .env — выполните make env"
fi

# 7. Реестр: без строки в hub.bots бот не сможет сообщить свой username и работать с пользователями.
last="$(find api/migrations -name '[0-9]*.sql' -printf '%f\n' | sort | tail -n 1)"
migration="api/migrations/$(printf '%04d' "$((10#${last%%_*} + 1))")_bot_$name.sql"
quote="'"
cat > "$migration" <<EOF
-- Бот $name в реестре. visible — показывать ли его людям (сайт, бот-хаб).
insert into hub.bots (code, name, visible) values
    ('$name', '${title//$quote/$quote$quote}', $visible)
on conflict (code) do nothing;
EOF

cat <<EOF
Бот '$name' создан: bots/$name
  - реестр: $migration, $shown
  - впишите реальный BOT_${upper}_TOKEN в .env
  - запуск: make up   (или: docker compose up -d --build bot-$name)
EOF
