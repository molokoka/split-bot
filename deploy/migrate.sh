#!/usr/bin/env bash
# Walks the Kapsule-to-VPS cutover, printing each infra command for the owner to run; it runs none itself.
set -u

PAUSE_LIMIT=1800
VPS="${SPLIT_VPS:-root@<vps-ip>}"
CLUSTER="${SPLIT_CLUSTER_ID:-<cluster-id>}"
REGION="${SPLIT_REGION:-fr-par}"
VOLUME_ZONE="${SPLIT_VOLUME_ZONE:-fr-par-1}"
COPY="${SPLIT_COPY:-$HOME/split-cutover-$(date +%Y%m%d).db}"
DATA=/mnt/split-data/bot
KAPSULE="kubectl -n split"

say() { printf '%s\n' "$*"; }
cmd() { printf '  $ %s\n' "$*"; }
on_vps() { cmd "ssh $VPS 'cd /opt/split && $*'"; }
now() { date +%s; }

stop() {
  say "$1"
  exit 1
}

confirm() {
  local answer
  while true; do
    printf '%s [y/n] ' "$1"
    read -r answer || stop "No answer: stopping here."
    case "$answer" in
      y | Y | yes) return 0 ;;
      n | N | no) return 1 ;;
    esac
  done
}

scale_kapsule_to_1() {
  cmd "$KAPSULE delete pod split-db-copy --ignore-not-found"
  cmd "$KAPSULE scale deployment/split-telegram-bot --replicas=1"
  cmd "$KAPSULE rollout status deployment/split-telegram-bot"
}

decommission() {
  say "  Note the volume handle of the PV bound to split-db before the cluster goes:"
  cmd "$KAPSULE get pvc split-db -o jsonpath='{.spec.volumeName}'"
  cmd "kubectl get pv <pv-name> -o jsonpath='{.spec.csi.volumeHandle}'"
  say "  Delete the cluster; its retained split-db volume survives this command:"
  cmd "scw k8s cluster delete $CLUSTER region=$REGION"
  say "  Then find that volume and delete it:"
  cmd "scw block volume list zone=$VOLUME_ZONE"
  cmd "scw block volume delete <volume-id> zone=$VOLUME_ZONE"
  say "  Keep $COPY on the Mac."
}

# gate STATE REHEARSAL(yes|no) COPY(ok|no|-) SECONDS_SINCE_SCALE_TO_0 CHECK(pass|fail|-); exits 0 to go on, 1 to stop
gate() {
  local state=$1 rehearsal=$2 copy=$3 seconds=$4 check=$5
  case "$state" in
    KapsuleLive)
      if [ "$rehearsal" != yes ]; then
        say "Rehearse again: fix the VPS setup and rehearse again; Kapsule keeps running."
        return 1
      fi
      say "Scale Kapsule to 0: the 30-minute pause starts now."
      cmd "$KAPSULE scale deployment/split-telegram-bot --replicas=0"
      ;;
    Paused)
      if [ "$seconds" -ge "$PAUSE_LIMIT" ]; then
        say "Roll back: the pause reached 30 minutes. Stop the VPS bot if it started, and bring Kapsule back."
        on_vps "docker compose down"
        scale_kapsule_to_1
        return 1
      elif [ "$copy" != ok ]; then
        say "Roll back: the copy failed. Bring Kapsule back; the VPS bot stays stopped."
        scale_kapsule_to_1
        return 1
      fi
      say "Go live: the copy is good. Start the VPS bot."
      on_vps "docker compose up -d"
      ;;
    VpsLive)
      if [ "$check" != pass ]; then
        say "Roll back: the VPS check failed. Stop the VPS bot and bring Kapsule back; its writes are dropped."
        on_vps "docker compose down"
        scale_kapsule_to_1
        return 1
      fi
      say "Decommission: the VPS bot passed its check. Decommission Kapsule."
      decommission
      ;;
  esac
}

show_gate() {
  say ""
  gate "$@"
}

paused_for() {
  local seconds
  seconds=$(($(now) - started))
  say "$((seconds / 60))m $((seconds % 60))s since Kapsule scaled to 0 (pause limit 30m)." >&2
  echo "$seconds"
}

copy_state() {
  local integrity local_sha vps_sha
  if [ ! -f "$COPY" ]; then
    say "No copy at $COPY." >&2
    echo no
    return
  fi
  integrity="$(sqlite3 "$COPY" 'PRAGMA integrity_check;' 2>&1)"
  local_sha="$(shasum -a 256 "$COPY" | cut -d' ' -f1)"
  say "Mac copy: integrity_check: $integrity; sha256: $local_sha" >&2
  printf 'Paste the sha256 the VPS printed: ' >&2
  if ! read -r vps_sha; then
    say "No answer: stopping here." >&2
    return 1
  fi
  vps_sha="${vps_sha%% *}"
  if [ "$integrity" = ok ] && [ "$vps_sha" = "$local_sha" ]; then echo ok; else echo no; fi
}

main() {
  local rehearsal=no copy check=fail seconds

  say "Kapsule-to-VPS cutover. Run each printed command yourself; this script runs none of them."
  say ""
  say "Rehearse with the test bot's token in /opt/split/.env and an empty data folder:"
  on_vps "docker compose pull && docker compose up -d"
  say "  Try /start, a split and /balance in a test chat. Then check that the backup service writes a backup:"
  on_vps "docker compose exec backup sh /usr/local/bin/backup.sh && ls $DATA/backups"
  on_vps "docker compose down && rm -rf $DATA/split.db $DATA/split.db-wal $DATA/split.db-shm $DATA/backups"
  confirm "Did the rehearsal pass?" && rehearsal=yes
  show_gate KapsuleLive "$rehearsal" - 0 - || exit 1

  say "  First swap /opt/split/.env to the production token, mode 600, without starting the bot."
  confirm "Did you scale Kapsule to 0?" || stop "Kapsule keeps running."
  started="$(now)"

  say ""
  say "Wait until Kapsule's pod is gone:"
  cmd "$KAPSULE get pods"
  until confirm "Does it show no pod?"; do
    seconds="$(paused_for)"
    if [ "$seconds" -ge "$PAUSE_LIMIT" ]; then
      show_gate Paused yes - "$seconds" -
      exit 1
    fi
    say "  Wait a few seconds and run it again."
  done

  say ""
  say "Copy the database out of PVC split-db, onto the Mac, then onto the VPS:"
  cmd "$KAPSULE run split-db-copy --image=alpine:3.20 --restart=Never --overrides='{\"spec\":{\"containers\":[{\"name\":\"split-db-copy\",\"image\":\"alpine:3.20\",\"command\":[\"sleep\",\"3600\"],\"volumeMounts\":[{\"name\":\"db\",\"mountPath\":\"/data\"}]}],\"volumes\":[{\"name\":\"db\",\"persistentVolumeClaim\":{\"claimName\":\"split-db\"}}]}}'"
  cmd "$KAPSULE wait --for=condition=Ready pod/split-db-copy --timeout=5m"
  cmd "$KAPSULE exec split-db-copy -- sh -c 'apk add --no-cache sqlite && sqlite3 /data/split.db \".backup /tmp/split.db\" && sqlite3 /tmp/split.db \"PRAGMA integrity_check;\"'"
  cmd "$KAPSULE cp split-db-copy:/tmp/split.db $COPY"
  cmd "$KAPSULE delete pod split-db-copy"
  # The bot exits without a checkpoint, so a failed earlier attempt leaves a WAL that SQLite would replay onto the copy.
  cmd "ssh $VPS rm -f $DATA/split.db-wal $DATA/split.db-shm"
  cmd "scp $COPY $VPS:$DATA/split.db"
  cmd "ssh $VPS sha256sum $DATA/split.db"
  if confirm "Is the copy at $COPY and on the VPS?"; then copy="$(copy_state)" || exit 1; else copy=no; fi
  show_gate Paused yes "$copy" "$(paused_for)" - || exit 1

  confirm "Did you start the VPS bot?" || stop "Then bring Kapsule back: $KAPSULE scale deployment/split-telegram-bot --replicas=1"

  say ""
  say "Check the VPS bot: the log shows 'Bot started, polling for updates...' and no '409 Conflict',"
  say "and /balance in your chat shows the balances from before the cutover."
  on_vps "docker compose logs --tail=50 split-telegram-bot"
  on_vps "docker compose logs split-telegram-bot | grep -c \"409 Conflict\""
  confirm "Did the check pass?" && check=pass
  show_gate VpsLive yes ok "$(paused_for)" "$check" || exit 1
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
  main "$@"
fi
