#!/bin/sh
# Контейнер бэкапов: pg_dump по крону в /backups.
set -eu
: "${BACKUP_CRON:=0 3 * * *}"
echo "$BACKUP_CRON /opt/backup/backup.sh >> /proc/1/fd/1 2>&1" > /etc/crontabs/root
echo "backup: schedule '$BACKUP_CRON', keep ${BACKUP_KEEP_DAYS:-14} days"
exec crond -f -l 8
