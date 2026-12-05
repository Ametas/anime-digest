#!/usr/bin/env bash
# Отчёт по `.env` для уборки и для показа: все переменные со скрытыми секретами, повторы, устаревшие и недостающие ключи.
#   make env-report            # читает .env рядом с .env.example
#   deploy/scripts/env-report.sh /путь/к/.env
# Секретом считается переменная с TOKEN, SECRET, PASSWORD, KEY, CLIENT_ID, DATABASE_URL, REDIS_URL в имени (кроме числовых `*_PER_MIN`, `*_SECS`,
# `*_DAYS`, `*_MS`, а также `*_ENABLED`/`*_STATUS`/`*_PREFIX`), а также любое значение, похожее на случайную строку (32 символа и больше без пробелов,
# не список слов через запятую). Вместо значения печатается «***» и длина. Остальное показывается как есть.
# Раздел «Можно удалить» перечисляет переменные, значение которых равно умолчанию из docker-compose.yml: такая строка в .env ничего не меняет.
# Отчёт безопасно пересылать целиком, но перед отправкой всё равно бегло просмотрите его.
set -euo pipefail
cd "$(dirname "$0")/../.."
env_file="${1:-.env}"
example=".env.example"
[[ -f "$env_file" ]] || { echo "нет файла $env_file" >&2; exit 1; }

# Строки KEY=VALUE без комментариев и пустых строк; значение без кавычек по краям и без хвостового комментария через « #».
parse() {
  awk '
    /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
    {
      line=$0; sub(/^[[:space:]]*export[[:space:]]+/, "", line)
      i=index(line, "="); if (i == 0) next
      key=substr(line, 1, i-1); val=substr(line, i+1)
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", key)
      sub(/[[:space:]]+#.*$/, "", val)
      if (val ~ /^".*"$/ || val ~ /^'"'"'.*'"'"'$/) val=substr(val, 2, length(val)-2)
      print NR "\t" key "\t" val
    }' "$1"
}

mask() { # mask KEY VALUE
  local key="$1" val="$2"
  if [[ -z "$val" ]]; then printf '(пусто)'; return; fi
  local by_name=0 by_value=0
  if [[ "$key" =~ (TOKEN|SECRET|PASSWORD|PASS$|KEY|CLIENT_ID|DATABASE_URL|REDIS_URL|PRIVATE|DSN) && ! "$key" =~ (_PER_|_SECS$|_DAYS$|_MS$|_MIN$|_ENABLED$|_STATUS$|_PREFIX$) ]]; then by_name=1; fi
  if [[ "${#val}" -ge 32 && ! "$val" =~ [[:space:]] && ! "$val" =~ ^[a-z_]+(,[a-z_]+)*$ ]]; then by_value=1; fi
  if (( by_name || by_value )); then
    printf '*** (%d симв.)' "${#val}"
  else
    printf '%s' "$val"
  fi
}

mapfile -t rows < <(parse "$env_file")
declare -A last count
for r in "${rows[@]}"; do
  IFS=$'\t' read -r _ key val <<<"$r"
  count[$key]=$(( ${count[$key]:-0} + 1 ))
  last[$key]="$val"
done

echo "== Повторы (Docker Compose берёт ПОСЛЕДНЕЕ значение; остальные нужно удалить)"
dups=0
for key in $(printf '%s\n' "${!count[@]}" | sort); do
  if (( count[$key] > 1 )); then
    dups=$((dups + 1))
    echo "  $key: ${count[$key]} раза; действует последнее: $(mask "$key" "${last[$key]}")"
    for r in "${rows[@]}"; do
      IFS=$'\t' read -r n k v <<<"$r"
      [[ "$k" == "$key" ]] && echo "      строка $n: $(mask "$k" "$v")"
    done
  fi
done
(( dups > 0 )) || echo "  повторов нет"

# Умолчания из docker-compose.yml: `${KEY:-значение}`; ключ с пустым умолчанием `${KEY:-}` тоже считается (пустое значение = не задано).
declare -A default
if [[ -f docker-compose.yml ]]; then
  while IFS=$'\t' read -r k v; do default[$k]="$v"; done < <(
    grep -oE '\$\{[A-Z0-9_]+:-[^}]*\}' docker-compose.yml | sed -E 's/^\$\{([A-Z0-9_]+):-(.*)\}$/\1\t\2/' | sort -u)
fi
echo
echo "== Можно удалить: значение равно умолчанию из docker-compose.yml (строка ничего не меняет)"
redundant=0
for key in $(printf '%s\n' "${!count[@]}" | sort); do
  if [[ -n "${default[$key]+x}" && "${last[$key]}" == "${default[$key]}" ]]; then
    redundant=$((redundant + 1)); echo "  $key=$(mask "$key" "${last[$key]}")"
  fi
done
(( redundant > 0 )) || echo "  таких нет"

if [[ -f "$example" ]]; then
  mapfile -t known < <(parse "$example" | cut -f2 | sort -u)
  echo
  echo "== В .env есть, а в $example нет (устарели, опечатка или ваша вставка: проверьте)"
  for key in $(printf '%s\n' "${!count[@]}" | sort); do
    printf '%s\n' "${known[@]}" | grep -qx "$key" || echo "  $key = $(mask "$key" "${last[$key]}")"
  done
  echo
  echo "== В $example есть, а в .env нет (будут значения по умолчанию)"
  missing=0
  for key in "${known[@]}"; do
    [[ -n "${count[$key]:-}" ]] || { missing=$((missing + 1)); }
  done
  echo "  $missing переменных (это нормально: большинство необязательны и в $example пустые)"
fi

echo
echo "== Все переменные .env (секреты скрыты, пустые не показаны)"
for key in $(printf '%s\n' "${!count[@]}" | sort); do
  [[ -n "${last[$key]}" ]] && echo "$key=$(mask "$key" "${last[$key]}")"
done
echo
echo "Пустых значений: $(for key in "${!count[@]}"; do [[ -z "${last[$key]}" ]] && echo x; done | wc -l)"
