#!/bin/sh
# Один дамп в формате custom (pg_restore). Старше BACKUP_KEEP_DAYS удаляется.
set -eu
: "${BACKUP_KEEP_DAYS:=14}"
file="/backups/${PGDATABASE}-$(date -u +%Y%m%dT%H%M%SZ).dump"
tmp="$file.part"
pg_dump --format=custom --file="$tmp"
mv "$tmp" "$file"
find /backups -name '*.dump' -mtime "+$BACKUP_KEEP_DAYS" -delete
echo "backup: wrote $file ($(du -h "$file" | cut -f1))"
