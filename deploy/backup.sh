#!/bin/sh
set -u

db="${BACKUP_DB:-/data/split.db}"
dir="${BACKUP_DIR:-/data/backups}"
day="${BACKUP_DATE:-$(date +%Y-%m-%d)}"
keep=7

backup="$dir/split-$day.db"
partial="$backup.partial"

fail() {
  rm -f "$partial"
  echo "backup failed: $1, no backup deleted" >&2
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
