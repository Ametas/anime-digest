#!/usr/bin/env bash
# Создаёт .env из .env.example, подставляя случайные секреты вместо CHANGE_ME.
# Существующий .env не трогает.
set -euo pipefail
cd "$(dirname "$0")/../.."

secret() { head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n'; }

if [[ -f .env ]]; then
  echo ".env уже существует — не трогаю"
  exit 0
fi

umask 077
while IFS= read -r line; do
  if [[ "$line" == LLM_MASTER_KEY= ]]; then
    line="LLM_MASTER_KEY=$(head -c 32 /dev/urandom | base64)"
  fi
  while [[ $line == *CHANGE_ME* ]]; do
    line="${line/CHANGE_ME/$(secret)}"
  done
  printf '%s\n' "$line"
done < .env.example > .env

echo ".env создан. Токены ботов (BOT_<NAME>_TOKEN) — заглушки: впишите реальные от @BotFather."
