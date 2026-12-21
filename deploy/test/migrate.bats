#!/usr/bin/env bats

MIGRATE="$BATS_TEST_DIRNAME/../migrate.sh"

setup() {
  stubs="$BATS_TEST_TMPDIR/stubs"
  calls="$BATS_TEST_TMPDIR/calls"
  mkdir -p "$stubs"
  : > "$calls"
  for tool in scw kubectl ssh docker scp; do
    printf '#!/bin/sh\necho "%s $*" >> "%s"\n' "$tool" "$calls" > "$stubs/$tool"
    chmod +x "$stubs/$tool"
  done
  PATH="$stubs:$PATH"

  export SPLIT_COPY="$BATS_TEST_TMPDIR/split.db"
  sqlite3 "$SPLIT_COPY" "CREATE TABLE expense(amount INTEGER); INSERT INTO expense VALUES (42);"
  copy_sha="$(shasum -a 256 "$SPLIT_COPY" | cut -d' ' -f1)"

  # shellcheck source=../migrate.sh
  source "$MIGRATE"
}

# One answer per prompt: rehearsal, scaled to 0, no pod, copy present, VPS sha256, bot started, check.
happy_answers() {
  printf '%s\n' y y y y "$copy_sha" y y
}

rolls_back() {
  [[ "${lines[0]}" == "Roll back:"* ]] || false
  [[ "$output" == *"kubectl -n split delete pod split-db-copy --ignore-not-found"* ]] || false
  [[ "$output" == *"--replicas=1"* ]] || false
  [ "$status" -eq 1 ]
}

@test "each gate state names its next step: rehearsal failed" {
  run gate KapsuleLive no - 0 -
  [ "$status" -eq 1 ]
  [[ "${lines[0]}" == "Rehearse again:"* ]] || false
  [[ "$output" != *"--replicas=0"* ]] || false
}

@test "each gate state names its next step: rehearsal passed" {
  run gate KapsuleLive yes - 0 -
  [ "$status" -eq 0 ]
  [[ "${lines[0]}" == "Scale Kapsule to 0:"* ]] || false
  [[ "$output" == *"kubectl -n split scale deployment/split-telegram-bot --replicas=0"* ]] || false
}

@test "each gate state names its next step: copy failed in time" {
  run gate Paused yes no 600 -
  rolls_back
  [[ "$output" == *"copy failed"* ]] || false
  [[ "$output" != *"up -d"* ]] || false
}

@test "each gate state names its next step: copy ok in time" {
  run gate Paused yes ok 600 -
  [ "$status" -eq 0 ]
  [[ "${lines[0]}" == "Go live:"* ]] || false
  [[ "$output" == *"docker compose up -d"* ]] || false
}

@test "each gate state names its next step: pause too long" {
  for copy in ok no -; do
    run gate Paused yes "$copy" 1800 -
    rolls_back
    [[ "$output" == *"30 minutes"* ]] || false
    [[ "$output" == *"docker compose down"* ]] || false
  done
}

@test "each gate state names its next step: check passed" {
  for seconds in 600 1800 7200; do
    run gate VpsLive yes ok "$seconds" pass
    [ "$status" -eq 0 ]
    [[ "${lines[0]}" == "Decommission:"* ]] || false
    [[ "$output" == *"scw k8s cluster delete"* ]] || false
    [[ "$output" == *"scw block volume delete"* ]] || false
  done
}

@test "each gate state names its next step: check failed in time" {
  run gate VpsLive yes ok 600 fail
  rolls_back
  [[ "$output" == *"check failed"* ]] || false
  [[ "$output" == *"docker compose down"* ]] || false
}

@test "each gate state names its next step: check failed late" {
  run gate VpsLive yes ok 1800 fail
  rolls_back
  [[ "$output" == *"check failed"* ]] || false
  [[ "$output" == *"docker compose down"* ]] || false
}

@test "each gate state names its next step: the pause ends at 30 minutes" {
  run gate Paused yes ok 1799 -
  [[ "${lines[0]}" == "Go live:"* ]] || false
  run gate Paused yes ok 1800 -
  [[ "${lines[0]}" == "Roll back:"* ]] || false
  run gate Paused yes ok 1860 -
  [[ "${lines[0]}" == "Roll back:"* ]] || false
}

@test "the live start is offered only after no Kapsule pod is confirmed" {
  run main < <(printf '%s\n' y y n n)

  [ "$status" -eq 1 ]
  [[ "$output" == *"kubectl -n split get pods"* ]] || false
  [[ "$output" != *"Go live:"* ]] || false
  [[ "$output" != *"kubectl -n split cp"* ]] || false
}

@test "the live start is offered only after no Kapsule pod is confirmed: a pod lingering 30 minutes rolls back" {
  now() {
    local t
    t="$(cat "$BATS_TEST_TMPDIR/clock" 2>/dev/null || echo 0)"
    echo $((t + 1000)) > "$BATS_TEST_TMPDIR/clock"
    echo "$t"
  }

  run main < <(printf '%s\n' y y n n n n)

  [[ "$output" == *"Roll back:"* ]] || false
  [[ "$output" != *"Go live:"* ]] || false
}

@test "the live start is offered only after no Kapsule pod is confirmed: the happy path" {
  run main < <(happy_answers)

  [ "$status" -eq 0 ]
  pods_line="$(grep -n 'kubectl -n split get pods' <<< "$output" | head -1 | cut -d: -f1)"
  live_line="$(grep -n '^Go live:' <<< "$output" | cut -d: -f1)"
  [ -n "$pods_line" ] && [ -n "$live_line" ] && [ "$pods_line" -lt "$live_line" ]
  [[ "$output" == *"Decommission:"* ]] || false
}

@test "a leftover WAL from an earlier attempt is removed before the copy lands on the VPS" {
  run main < <(happy_answers)

  [ "$status" -eq 0 ]
  rm_line="$(grep -n 'rm -f .*split.db-wal .*split.db-shm' <<< "$output" | head -1 | cut -d: -f1)"
  scp_line="$(grep -n "scp .*split.db" <<< "$output" | head -1 | cut -d: -f1)"
  [ -n "$rm_line" ] && [ -n "$scp_line" ] && [ "$rm_line" -lt "$scp_line" ]
}

@test "a copy whose sha256 differs from the VPS's rolls Kapsule back" {
  run main < <(printf '%s\n' y y y y 0000 y y)

  [[ "$output" == *"Roll back:"* ]] || false
  [[ "$output" != *"Go live:"* ]] || false
}

@test "a copy whose sha256 matches the whole sha256sum line pasted goes live" {
  run main < <(printf '%s\n' y y y y "$copy_sha  /mnt/split-data/bot/split.db" y y)

  [ "$status" -eq 0 ]
  [[ "$output" == *"Go live:"* ]] || false
  [[ "$output" != *"Roll back:"* ]] || false
}

@test "no answer at the sha256 prompt stops without blaming the copy" {
  run main < <(printf '%s\n' y y y y)

  [ "$status" -eq 1 ]
  [[ "$output" == *"No answer: stopping here."* ]] || false
  [[ "$output" != *"copy failed"* ]] || false
  [[ "$output" != *"Go live:"* ]] || false
}

@test "a copy that fails integrity_check rolls Kapsule back" {
  printf 'not a database %.0s' $(seq 100) > "$SPLIT_COPY"
  copy_sha="$(shasum -a 256 "$SPLIT_COPY" | cut -d' ' -f1)"

  run main < <(happy_answers)

  [[ "$output" == *"Roll back:"* ]] || false
  [[ "$output" != *"Go live:"* ]] || false
}

@test "a failed VPS check rolls Kapsule back" {
  run main < <(printf '%s\n' y y y y "$copy_sha" y n)

  [[ "$output" == *"Roll back:"* ]] || false
  [[ "$output" != *"Decommission:"* ]] || false
}

@test "the cluster delete command never deletes the volume" {
  run gate VpsLive yes ok 600 pass

  delete="$(grep 'scw k8s cluster delete' <<< "$output")"
  [ -n "$delete" ]
  [[ "$delete" != *with-additional-resources* ]] || false
  run grep -c with-additional-resources "$MIGRATE"
  [ "$output" = 0 ]
}

@test "the cutover script only prints infra commands" {
  run bash "$MIGRATE" < <(happy_answers)

  [ "$status" -eq 0 ]
  [[ "$output" == *"Decommission:"* ]] || false
  [ ! -s "$calls" ]
}
