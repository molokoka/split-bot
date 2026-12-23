#!/bin/sh
set -u

db="${BACKUP_DB:-/data/split.db}"
dir="${BACKUP_DIR:-/data/backups}"
day="${BACKUP_DATE:-$(date +%Y-%m-%d)}"
metrics="${BACKUP_METRICS_DIR:-/data/metrics}"
keep=7

backup="$dir/split-$day.db"
partial="$backup.partial"

# Alloy's textfile collector reads backup.prom, never the .tmp it is written through.
record() {
  now="$(date +%s)"
  last_success="$(sed -n 's/^split_backup_last_success_timestamp_seconds //p' "$metrics/backup.prom" 2>/dev/null)"
  [ "$1" = 1 ] && last_success="$now"
  mkdir -p "$metrics" || return 0
  {
    echo "split_backup_last_run_timestamp_seconds $now"
    echo "split_backup_last_run_success $1"
    [ -z "$last_success" ] || echo "split_backup_last_success_timestamp_seconds $last_success"
  } > "$metrics/backup.prom.tmp" && mv -f "$metrics/backup.prom.tmp" "$metrics/backup.prom"
}

fail() {
  rm -f "$partial"
  echo "backup failed: $1, no backup deleted" >&2
  record 0
  exit 1
}

# sqlite3 would create an empty database at a missing path and back that up.
[ -f "$db" ] || fail "$db does not exist"
mkdir -p "$dir" || fail "cannot create $dir"
rm -f "$partial"
sqlite3 -cmd '.timeout 10000' "$db" ".backup '$partial'" || fail ".backup of $db"
check="$(sqlite3 "$partial" 'PRAGMA integrity_check;' 2>&1)"
[ "$check" = ok ] || fail "integrity_check: $check"
mv -f "$partial" "$backup" || fail "cannot write $backup"
echo "backup written: $backup"
record 1

set -- "$dir"/split-[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9].db
while [ "$#" -gt "$keep" ]; do
  if [ "$1" = "$backup" ]; then
    first="$1"
    shift
    set -- "$@" "$first"
    continue
  fi
  rm -f "$1" && echo "backup pruned: $1"
  shift
done
