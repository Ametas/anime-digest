#!/usr/bin/env bash
# Обновляет боты-заглушки из bots/_template (код и go.mod). Боты из bots/.custom (с собственной логикой) не трогает.
# `make sync-bots`: нужен после изменений в шаблоне, пока заглушки не обросли своим кодом.
set -euo pipefail
cd "$(dirname "$0")/../.."

custom="bots/.custom"
for dir in bots/*/; do
  name="$(basename "$dir")"
  [[ "$name" == "_template" || ! -f "$dir/go.mod" ]] && continue
  if [[ -f "$custom" ]] && grep -qxF "$name" "$custom"; then
    echo "пропускаю $name (свой код, см. $custom)"
    continue
  fi
  rm -f "$dir"/*.go
  cp bots/_template/*.go "$dir/"
  sed "s#bots/_template#bots/$name#g" bots/_template/go.mod > "$dir/go.mod"
  cp bots/_template/go.sum "$dir/go.sum"
  echo "обновлён $name"
done
