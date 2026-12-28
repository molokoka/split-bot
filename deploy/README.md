# Deploying the split bot to a VPS

The bot runs on one Scaleway DEV1-S instance under Docker Compose. Its SQLite database lives on a 5 GB block
volume attached to the instance, and a nightly backup service keeps the newest 7 copies on the same volume.

| File | What it is |
|------|------------|
| `compose.yaml` | The bot (one service, image pinned to a commit SHA), the `backup` service and the `alloy` collector. |
| `backup.sh` | The nightly backup that the `backup` service runs at 03:00 UTC. |
| `cloud-init.yaml` | The instance's user data: Docker, key-only SSH, security updates, and the volume. |
| `config.alloy` | What `alloy` collects and where it sends it: a short list of host and container metrics, and the containers' logs, to Cockpit. |
| `alerts.yaml` | The alert rules: bot down, VPS silent, backup failed, backup missing (see [Alerts](#alerts)). |
| `dashboard.json` | The "Split VPS" Grafana dashboard, imported by hand into Cockpit (see [Observability](#observability)). |
| `.env` | The bot token and the owner's Telegram account id. It exists only on the VPS, in `/opt/split/.env`, and git ignores it. |
| `.env.cockpit` | Alloy's Cockpit token. It exists only on the VPS, in `/opt/split/.env.cockpit`, and git ignores it. |

On the VPS, the volume is mounted on `/mnt/split-data` by its label `split-data`. The bot's data folder is
`/mnt/split-data/bot`, mounted as `/data` in both containers: `split.db` and `backups/` are in it. Compose
never creates that folder (`create_host_path: false`). Without the mounted volume the folder is missing, so
`docker compose up` fails instead of starting the bot on an empty database on the local disk.

## Commands used below

The `scw` commands need the Scaleway CLI logged in to the split project (`scw init`). Check the flags with
`scw <command> --help` if a command is refused: the CLI changes between versions. Set these once per shell:

```bash
ZONE=fr-par-1            # use fr-par-2 if fr-par-1 has no DEV1-S in stock; everything must be in one zone
REGISTRY=rg.fr-par.scw.cloud/split
```

## 1. Your SSH key

The instance accepts SSH keys only: `cloud-init.yaml` turns password login off. Scaleway copies the project's SSH
keys onto the instance when it first boots, so add yours before you create it:

```bash
scw iam ssh-key create name=split-owner public-key="$(cat ~/.ssh/id_ed25519.pub)"
```

(Or in the console: Organization, then IAM, then SSH keys.)

## 2. Security group: SSH only

Drop all inbound traffic except TCP 22, and accept all outbound (the bot polls Telegram and pulls images):

```bash
scw instance security-group create name=split-ssh-only zone=$ZONE \
  inbound-default-policy=drop outbound-default-policy=accept stateful=true
scw instance security-group create-rule zone=$ZONE security-group-id=<group-id> \
  direction=inbound action=accept protocol=TCP dest-port-from=22 ip-range=0.0.0.0/0
```

## 3. The instance and its volume

Create the DEV1-S stopped, with a flexible IPv4, the security group and `cloud-init.yaml` as user data. Create the
volume in the same zone, attach it, then start the instance, so cloud-init finds the volume on its first boot:

```bash
scw instance server create name=split type=DEV1-S image=ubuntu_noble zone=$ZONE ip=new \
  security-group-id=<group-id> cloud-init=@deploy/cloud-init.yaml stopped=true
scw block volume create name=split-data from-empty.size=5GB perf-iops=5000 zone=$ZONE
scw instance server attach-volume server-id=<server-id> volume-id=<volume-id> volume-type=sbs_volume zone=$ZONE
scw instance server start <server-id> zone=$ZONE
```

On its first boot cloud-init installs Docker (enabled at boot), turns on `unattended-upgrades` for security
updates (it never reboots: reboot by hand after a kernel update) and runs `/usr/local/sbin/split-data-volume`:

- a blank volume (no filesystem, and its first MiB all zeros) is formatted as ext4 labelled `split-data`,
  mounted, and given the `bot` data folder;
- a volume already labelled `split-data` (an old one, on a rebuilt instance) is mounted, never formatted, so the
  bot comes back with its data;
- any other filesystem is left alone: neither formatted nor mounted, and the boot log names the device;
- with no volume the boot goes on, and Compose refuses to start the bot.

If you attach the volume after the first boot, run `sudo /usr/local/sbin/split-data-volume` once by hand.

## 4. Check the instance

```bash
VPS=root@<flexible-ip>
ssh $VPS cloud-init status --wait
ssh $VPS 'grep split-data-volume /var/log/cloud-init-output.log; findmnt /mnt/split-data; ls -ld /mnt/split-data/bot'
ssh $VPS 'systemctl is-enabled docker; systemctl is-active unattended-upgrades'
```

Then check that a password login is refused. This must fail with `Permission denied (publickey)` and never ask
for a password:

```bash
ssh -o PubkeyAuthentication=no -o PreferredAuthentications=password,keyboard-interactive $VPS
```

## 5. Registry access for the VPS

The VPS pulls the image with its own read-only key, not yours. In the console, under IAM:

1. Create an application `split-vps-registry`.
2. Create a policy for it with the permission set `ContainerRegistryReadOnly`, scoped to the split project.
3. Create an API key for the application, and log the VPS in with its secret key:

```bash
ssh $VPS 'docker login rg.fr-par.scw.cloud -u nologin --password-stdin' <<< '<secret-key>'
```

## 6. Build and push the image

Build for the VPS's platform on the Mac (BuildKit cross-compiles, see the main README) and tag it with the commit's
short SHA, never `latest`:

```bash
TAG=$(git rev-parse --short HEAD)
docker buildx build --platform linux/amd64 -t $REGISTRY/split-telegram-bot:$TAG --push .
```

Then set that tag on the bot's `image:` line in `deploy/compose.yaml`.

## 7. Deploy

```bash
ssh $VPS mkdir -p /opt/split
scp deploy/compose.yaml deploy/backup.sh deploy/config.alloy $VPS:/opt/split/
ssh $VPS 'install -m 600 /dev/null /opt/split/.env'
ssh $VPS   # then write TELEGRAM_BOT_TOKEN=<token> and TELEGRAM_OWNER_ID=<your account id> into /opt/split/.env
ssh $VPS 'cd /opt/split && docker compose pull && docker compose up -d'
ssh $VPS 'cd /opt/split && docker compose logs -f split-telegram-bot'
```

Create `/opt/split/.env.cockpit` first (see [Observability](#observability)), or `docker compose up` refuses to
start. The log shows `Bot started, polling for updates...`. All services restart on their own after a crash or a
reboot (`restart: unless-stopped`); their logs rotate at 3 files of 10 MB.

`TELEGRAM_OWNER_ID` is the numeric id of the one Telegram account that gets the daily vocabulary digest, the daily
review cards, `/rank` and `/review`, in its private chat with the bot. Without it the bot only splits expenses. The
digest is up to five messages, one per concept. The cards follow it, one message per kept concept that is due for
review; `/review` sends the due cards at any time. Both go out from 07:00 UTC; to change that hour for both, add
`LEARN_DAILY_HOUR=<0 to 23>`. If Telegram can not be reached, the cards that were not sent stay due for `/review` or the
next morning. The bot refuses to start if either value is wrong. Telegram lets the bot write to that account only after
it has sent the bot `/start`.

To redeploy, build and push a new tag (step 6), copy the changed `compose.yaml`, and run
`docker compose pull && docker compose up -d` again. Compose stops the old bot before it starts the new one, so two
bots never poll at once.

## 8. Rehearse with a test token

Before the real bot moves, run the whole setup with a second bot from BotFather:

1. Put the test bot's token in `/opt/split/.env`, with an empty data folder.
2. `docker compose up -d`, then try `/start`, a split and `/balance` in a test chat.
3. Check that the backup works: `docker compose exec backup sh /usr/local/bin/backup.sh`, then
   `ls /mnt/split-data/bot/backups`.
4. `docker compose down`, and remove the test data:
   `rm -rf /mnt/split-data/bot/split.db /mnt/split-data/bot/split.db-wal /mnt/split-data/bot/split.db-shm /mnt/split-data/bot/backups`.

## Observability

`alloy` sends metrics and logs to Scaleway Cockpit, where they show in the project's Grafana
(`scw cockpit grafana get` prints its address; sign in with your Scaleway account). It keeps only the ~40 series the
dashboard uses, once a minute, which is about 1.8 million samples a month (well under €1 at Cockpit's €0.15 per
million). Logs are a few MB a month. Metrics are kept 31 days, logs 7.

Cockpit's data sources and Alloy's token, made once (the endpoints in `config.alloy` are these data sources'):

```bash
scw cockpit data-source create name=split-vps-metrics type=metrics
scw cockpit data-source create name=split-vps-logs type=logs
scw cockpit token create name=split-vps-alloy token-scopes.0=write_only_metrics token-scopes.1=write_only_logs -o json \
  | python3 -c 'import json,sys; print("COCKPIT_TOKEN=" + json.load(sys.stdin)["secret_key"])' \
  | ssh $VPS 'umask 077; cat > /opt/split/.env.cockpit'
```

The token goes straight to the VPS and is never shown. To replace it, delete it with `scw cockpit token delete`, run
the last command again, then `docker compose up -d --force-recreate alloy`.

To change what is collected, edit `config.alloy`, copy it to `/opt/split/`, and run
`docker compose restart alloy`. Starting or restarting `alloy` alone never touches the bot.

The dashboard: in Grafana, Dashboards → New → Import, paste `dashboard.json`. It finds the two data sources by name.
It shows how long the bot has run and when cAdvisor last saw it, each container's memory and CPU, the VPS's CPU
(steal is CPU other tenants of the shared host took), memory and disks, and the logs with an errors-only view.

`alloy` mounts the Docker and containerd sockets to read container metrics and logs. Read-only mounts don't limit
what a socket allows, so treat the `alloy` image like root on the VPS: keep it pinned to a digest.

## Alerts

Cockpit's Alertmanager emails the contact point when a rule in `alerts.yaml` fires, and again when it resolves:

| Alert | Fires when |
|-------|------------|
| `SplitBotDown` | cAdvisor hasn't seen the bot's container for 3 minutes, for 2 minutes. |
| `SplitVpsSilent` | No metrics from the VPS for 10 minutes: the VPS, `alloy` or the network is down. |
| `SplitBackupFailed` | The last backup failed. It stays firing until one succeeds. |
| `SplitBackupMissing` | No backup has succeeded for 26 hours. |

`SplitBotDown` can't see a dead VPS (no data means nothing to compare), which is why `SplitVpsSilent` exists.
The backup alerts read `/mnt/split-data/bot/metrics/backup.prom`, which `backup.sh` rewrites on every run and
`alloy`'s textfile collector reads; Cockpit's log rules can't look back further than an hour.

Set up once:

```bash
scw cockpit alert-manager enable
scw cockpit contact-point create email.to=<address> send-resolved-notifications=true
```

To change the rules, edit `alerts.yaml` and push it with a token that can write rules, then delete the token:

```bash
scw cockpit token create name=split-alert-rules token-scopes.0=full_access_metrics_rules -o json > /tmp/t.json
curl -X POST -H "X-Token: $(jq -r .secret_key /tmp/t.json)" -H 'Content-Type: application/yaml' \
  --data-binary @deploy/alerts.yaml \
  https://b3dce9bc-7754-4861-9caf-8c901fc131b4.metrics.cockpit.fr-par.scw.cloud/prometheus/config/v1/rules/split
scw cockpit token delete "$(jq -r .id /tmp/t.json)" && rm /tmp/t.json
```

## Backups and restoring one

Every night at 03:00 UTC the `backup` service writes `/mnt/split-data/bot/backups/split-YYYY-MM-DD.db` with
SQLite's online backup, checks it with `integrity_check`, and only then deletes the oldest backups until 7 remain. A
failed run deletes nothing. `docker compose logs backup` shows each run. The backups are on the same volume as the
database, so they don't survive losing the volume.

To restore one:

```bash
ssh $VPS
cd /opt/split
sqlite3 /mnt/split-data/bot/backups/split-2026-12-20.db 'PRAGMA integrity_check;'   # must print ok
docker compose stop split-telegram-bot
sqlite3 /mnt/split-data/bot/split.db ".backup /mnt/split-data/bot/split.db.before-restore"
rm -f /mnt/split-data/bot/split.db-wal /mnt/split-data/bot/split.db-shm
cp /mnt/split-data/bot/backups/split-2026-12-20.db /mnt/split-data/bot/split.db
docker compose start split-telegram-bot
```

## Tests

`./gradlew check` runs the Compose and cloud-init specs. The scripts' tests are separate: run
`bats deploy/test` (needs `bats` and `sqlite3`, e.g. `brew install bats-core`).
