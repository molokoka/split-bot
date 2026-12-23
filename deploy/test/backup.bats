#!/usr/bin/env bats

setup() {
  data="$BATS_TEST_TMPDIR/data"
  mkdir -p "$data/backups"
  sqlite3 "$data/split.db" "CREATE TABLE expense(amount INTEGER); INSERT INTO expense VALUES (42);"
  export BACKUP_DB="$data/split.db" BACKUP_DIR="$data/backups" BACKUP_METRICS_DIR="$data/metrics"
}

metric() {
  sed -n "s/^$1 //p" "$BACKUP_METRICS_DIR/backup.prom"
}

backup_on() {
  BACKUP_DATE="$1" run sh "$BATS_TEST_DIRNAME/../backup.sh"
}

old_backups() {
  local day
  for day in "$@"; do
    sqlite3 "$BACKUP_DIR/split-$day.db" "CREATE TABLE expense(amount INTEGER);"
  done
}

backups() {
  ls "$BACKUP_DIR"
}

@test "a backup keeps the newest seven" {
  old_backups 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21 2026-12-22

  backup_on 2026-12-23

  [ "$status" -eq 0 ]
  [ "$(backups | wc -l | tr -d ' ')" -eq 7 ]
  [ ! -e "$BACKUP_DIR/split-2026-12-16.db" ]
  [ "$(sqlite3 "$BACKUP_DIR/split-2026-12-23.db" 'SELECT amount FROM expense;')" = 42 ]
}

@test "a backup keeps all of six or seven" {
  old_backups 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20

  backup_on 2026-12-21
  [ "$status" -eq 0 ]
  [ "$(backups | wc -l | tr -d ' ')" -eq 6 ]

  backup_on 2026-12-22
  [ "$status" -eq 0 ]
  [ "$(backups | wc -l | tr -d ' ')" -eq 7 ]
  [ -e "$BACKUP_DIR/split-2026-12-16.db" ]
}

@test "a backup dated before the existing ones keeps itself" {
  old_backups 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21 2026-12-22

  backup_on 2026-01-01

  [ "$status" -eq 0 ]
  [ "$(backups | wc -l | tr -d ' ')" -eq 7 ]
  [ "$(sqlite3 "$BACKUP_DIR/split-2026-01-01.db" 'SELECT amount FROM expense;')" = 42 ]
  [ ! -e "$BACKUP_DIR/split-2026-12-16.db" ]
}

@test "a backup waits for a database locked by the bot" {
  sqlite3 "$BACKUP_DB" "BEGIN EXCLUSIVE;" "INSERT INTO expense VALUES (7);" ".shell sleep 2" "COMMIT;" &
  sleep 0.5

  backup_on 2026-12-22
  wait

  [ "$status" -eq 0 ]
  [ -e "$BACKUP_DIR/split-2026-12-22.db" ]
}

@test "a same-day rerun replaces that day's backup" {
  old_backups 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21
  backup_on 2026-12-22
  sqlite3 "$BACKUP_DB" "INSERT INTO expense VALUES (7);"

  backup_on 2026-12-22

  [ "$status" -eq 0 ]
  [ "$(backups | wc -l | tr -d ' ')" -eq 7 ]
  [ -e "$BACKUP_DIR/split-2026-12-16.db" ]
  [ "$(sqlite3 "$BACKUP_DIR/split-2026-12-22.db" 'SELECT count(*) FROM expense;')" = 2 ]
}

@test "a failed backup deletes nothing" {
  old_backups 2026-12-15 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21 2026-12-22
  before="$(backups)"
  printf 'not a sqlite database, just bytes that fill a page %.0s' $(seq 200) > "$BACKUP_DB"

  backup_on 2026-12-22

  [ "$status" -eq 1 ]
  [ "$(backups)" = "$before" ]
}

@test "a failed backup on a missing database deletes nothing" {
  old_backups 2026-12-14 2026-12-15 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21
  before="$(backups)"
  rm "$BACKUP_DB"

  backup_on 2026-12-22

  [ "$status" -eq 1 ]
  [ "$(backups)" = "$before" ]
  [ ! -e "$BACKUP_DB" ]
}

@test "a backup that fails its integrity check deletes nothing" {
  old_backups 2026-12-14 2026-12-15 2026-12-16 2026-12-17 2026-12-18 2026-12-19 2026-12-20 2026-12-21
  corrupt_index "$BACKUP_DB"
  [ "$(sqlite3 "$BACKUP_DB" 'PRAGMA integrity_check;')" != ok ]
  before="$(backups)"

  backup_on 2026-12-22

  [ "$status" -eq 1 ]
  [ "$(backups)" = "$before" ]
  [ -z "$(ls "$BACKUP_DIR" | grep -v '^split-....-..-..\.db$')" ]
}

@test "a backup records its success for the alerts" {
  backup_on 2026-12-22

  [ "$status" -eq 0 ]
  [ "$(metric split_backup_last_run_success)" = 1 ]
  [ -n "$(metric split_backup_last_success_timestamp_seconds)" ]
  [ "$(metric split_backup_last_success_timestamp_seconds)" = "$(metric split_backup_last_run_timestamp_seconds)" ]
  [ -z "$(ls "$BACKUP_METRICS_DIR" | grep -v '^backup\.prom$')" ]
}

@test "a failed backup records the failure and keeps the last success time" {
  backup_on 2026-12-22
  last_success="$(metric split_backup_last_success_timestamp_seconds)"
  rm "$BACKUP_DB"

  backup_on 2026-12-23

  [ "$status" -eq 1 ]
  [ "$(metric split_backup_last_run_success)" = 0 ]
  [ "$(metric split_backup_last_success_timestamp_seconds)" = "$last_success" ]
}

@test "a first backup that fails records no success time" {
  rm "$BACKUP_DB"

  backup_on 2026-12-22

  [ "$status" -eq 1 ]
  [ "$(metric split_backup_last_run_success)" = 0 ]
  [ -z "$(metric split_backup_last_success_timestamp_seconds)" ]
}

corrupt_index() {
  sqlite3 "$1" "ALTER TABLE expense ADD COLUMN note TEXT; UPDATE expense SET note = 'lunch';
    CREATE INDEX expense_amount ON expense(amount);"
  sqlite3 "$1" ".dbconfig defensive off" "PRAGMA writable_schema = ON;" \
    "UPDATE sqlite_master SET sql = 'CREATE INDEX expense_amount ON expense(note)' WHERE name = 'expense_amount';"
}
