#!/usr/bin/env bash
# Версия Postgres зафиксирована решением владельца: 18 (.claude/SPECS.md, раздел «Принятые решения»).
# Скрипт падает, если в конфигах появился другой тег или одна из точек отстала. В `make lint` и в CI.
set -euo pipefail
cd "$(dirname "$0")/../.."

want="postgres:18-alpine"
files=(docker-compose.yml docker-compose.dev.yml .github/workflows/ci.yml deploy/scripts/test-db.sh)

fail=0
for f in "${files[@]}"; do
  # любой postgres:<число> в конфиге обязан быть нужным тегом
  if bad="$(grep -nE 'postgres:[0-9]' "$f" | grep -v "$want" || true)" && [[ -n "$bad" ]]; then
    echo "$f: версия Postgres не $want:"; echo "$bad"; fail=1
  fi
done
# и обязательные точки действительно используют её
for f in docker-compose.yml .github/workflows/ci.yml deploy/scripts/test-db.sh; do
  grep -q "$want" "$f" || { echo "$f: нет $want"; fail=1; }
done
[[ $(grep -c "image: $want" docker-compose.yml) -eq 2 ]] || { echo "docker-compose.yml: postgres и backup должны быть на $want"; fail=1; }

[[ $fail -eq 0 ]] && echo "Postgres: везде $want"
exit $fail
