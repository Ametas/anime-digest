#!/usr/bin/env bash
# Обновляет боты-заглушки из bots/_template (код и go.mod). Боты из bots/.custom (с собственной логикой) не трогает.
# `make sync-bots`: нужен после изменений в шаблоне, пока заглушки не обросли своим кодом.
# Если у бота вне списка есть файлы, которых нет в шаблоне, это свой код: скрипт ничего не трогает и просит дописать бота в список.
set -euo pipefail
cd "$(dirname "$0")/../.."

custom="bots/.custom"
stubs=()
unlisted=0
for dir in bots/*/; do
  name="$(basename "$dir")"
  [[ "$name" == "_template" || ! -f "$dir/go.mod" ]] && continue
  if [[ -f "$custom" ]] && grep -qxF "$name" "$custom"; then
    echo "пропускаю $name (свой код, см. $custom)"
    continue
  fi
  own="$(comm -13 <(ls -A bots/_template) <(ls -A "$dir") | paste -sd ' ')"
  if [[ -n "$own" ]]; then
    echo "$name: есть свой код ($own), но бота нет в $custom" >&2
    unlisted=1
    continue
  fi
  stubs+=("$name")
done
if ((unlisted)); then
  echo "ничего не изменено: допишите этих ботов в $custom и повторите" >&2
  exit 1
fi

for name in "${stubs[@]}"; do
  dir="bots/$name"
  rm -f "$dir"/*.go
  cp bots/_template/*.go "$dir/"
  sed "s#bots/_template#bots/$name#g" bots/_template/go.mod > "$dir/go.mod"
  cp bots/_template/go.sum "$dir/go.sum"
  echo "обновлён $name"
done
