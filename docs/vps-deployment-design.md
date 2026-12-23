# VPS deployment design

## Purpose

Run the Telegram bot on one cheap Scaleway VPS (about €11 a month) under Docker Compose, with its SQLite database
on an attached block volume and nightly backups.

## Design

- **Host**: one DEV1-S instance (x86-64, 2 vCPU, 2 GiB) in fr-par-1, on Ubuntu 24.04, with a flexible IPv4. IPv6
  alone isn't enough: the container registry and `ghcr.io` had no AAAA record when this was checked (2026-12-16).
  `deploy/cloud-init.yaml` sets the host up on first boot: Docker Engine with the compose plugin, enabled at boot;
  `unattended-upgrades` for security updates, never rebooting on its own; and SSH by key only (no password, root by
  key only).
- **Firewall**: a security group that drops all inbound traffic except TCP 22. The bot only makes outbound calls to
  Telegram, so nothing else listens.
- **Image**: the root `Dockerfile` cross-compiles on the Mac (`docker buildx build --platform linux/amd64`) into
  `gcr.io/distroless/cc-debian12`, which runs it as root. It is pushed by hand to `rg.fr-par.scw.cloud/split`, tagged
  with the commit's short SHA, never `latest`. The VPS pulls with its own read-only IAM key, not the owner's. There
  is no CI/CD.
- **Compose** (`deploy/compose.yaml`, in `/opt/split` on the host):
  - One `split-telegram-bot` service, never scaled, because two processes long-polling one token steal each other's
    updates (`409 Conflict`).
  - `restart: unless-stopped`, so it survives crashes and reboots. Limits are 32 MiB of memory and 0.25 CPU, and
    logs rotate as json-file, 3 × 10 MB.
  - The token comes from `/opt/split/.env`, which git ignores (`deploy/.env`) and which exists only on the host.
  - A redeploy is `docker compose pull && up -d`. Compose stops the old container before it starts the new one, so
    two bots never poll at once.
- **Storage**: a 5 GB block volume, labelled `split-data` and mounted at `/mnt/split-data` with `nofail`. The bot's
  `/data` is a bind mount of `/mnt/split-data/bot` with `create_host_path: false`. That folder exists only on the
  volume, so without the volume Compose refuses to start, rather than running the bot on an empty database on the
  local disk. Cloud-init formats the volume only when it is blank (no filesystem and a zeroed first MiB), so a volume
  moved to a rebuilt instance keeps its data.
- **Backups**: a `backup` service (alpine pinned by digest) runs `deploy/backup.sh` from `crond` at 03:00 UTC.
  - It writes `split-YYYY-MM-DD.db` with `sqlite3 .backup`, never a file copy, so it never captures a half-written
    state, and checks it with `integrity_check`.
  - Only after that check passes does it delete the oldest backups until 7 remain. A failed run deletes nothing.
  - The backups live on the same volume, so losing the volume loses them too.

`deploy/README.md` walks through provisioning, deploys, the rehearsal with a test bot, and restoring a backup.

## Observability

A Grafana Alloy service in the same Compose project sends a short allowlist of host (node exporter) and container
(cAdvisor) metrics, and the project's container logs, to Scaleway Cockpit data sources `split-vps-metrics` and
`split-vps-logs`, with a write-only token kept in `/opt/split/.env.cockpit`. Cockpit bills per sample, so
`config.alloy` keeps only what `deploy/dashboard.json` uses, scraped once a minute.

`deploy/alerts.yaml` holds four rules, pushed to the metrics data source's ruler and emailed by Cockpit's
Alertmanager: the bot's container unseen, the VPS sending nothing, the last backup failed, and no successful backup
for 26 hours. `backup.sh` writes its outcome to `backup.prom` for node exporter's textfile collector, because Cockpit's
log ruler limits rules to a one-hour range.

## Testing

`./gradlew check` runs `DeployComposeSpec` and `CloudInitSpec` (the deploy files' invariants), and `bats deploy/test`
runs the script tests. The smoke suite (`./gradlew :e2e:smoke:test`) runs the bot against a fake Telegram server
under its own Compose file, `e2e/compose/compose.yaml`.

## History

The bot ran on a Scaleway Kapsule cluster from September to December 2026: a one-replica `Recreate` Deployment
with a `scw-bssd-retain` PVC and a plain Kubernetes Secret. The VPS replaced it on 2026-12-21, cutting the monthly
cost from about €17 to about €11. The Kubernetes manifests and the kind-based smoke suite were deleted after the
move, and the one-time cutover script (`deploy/migrate.sh`) once the VPS had run for two days.

## Out of scope

- CI/CD image build and push.
- Managed secrets (Scaleway Secret Manager).
- High availability, and backups off the volume.
