# split

A Telegram bot that splits shared expenses within a group and tracks who owes whom.

A Rust (Cargo) workspace, plus Kotlin/Gradle modules for the end-to-end tests:

- `core` (`split-core`) — domain logic (balances, settlements), no I/O.
- `storage` (`split-storage`) — SQLite persistence via `rusqlite`, with a migration runner that keeps Flyway's `flyway_schema_history` table.
- `telegram` (`split-telegram`) — the bot adapter: command parsing, message formatting, the Telegram HTTP API client, and the composition root (`src/main.rs`).
- `e2e/fake-telegram`, `e2e/smoke` (Gradle) — a fake Telegram server and the smoke suite that runs the bot's image against it.

## Prerequisites

- Rust 1.96 or newer (`rustup` installs it)
- JDK 17, only for the `e2e` modules
- A Telegram account, if you want to run the bot against real Telegram (see below)

No other setup is required — Cargo and `./gradlew` (the wrapper) download all dependencies on first run.

## Running locally (tests)

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Runs the unit tests across `core`, `storage` and `telegram`, then the lints. This is the normal local dev loop — no Telegram token or network access needed.

Run one crate or one test when iterating:

```bash
cargo test -p split-telegram command_router
```

The `e2e` modules' own unit tests and lints (`fake-telegram`, the smoke module's `unitTest`, ktlint, detekt) run with Gradle:

```bash
./gradlew check
```

Use `check`, not `test`: `./gradlew test` skips the smoke module's unit tests.

### Smoke tests on a local Kubernetes cluster

```bash
./gradlew :e2e:smoke:test
```

Builds the production image and deploys it with the production manifests in `e2e/k8s/base` (through the test overlay in `e2e/k8s/overlays/e2e`) to a local [kind](https://kind.sigs.k8s.io) cluster named `split-e2e`, next to a fake Telegram server (`e2e/fake-telegram`), then talks Telegram to the bot. The run deploys one namespace and resets the bot's database (through a `sqlite` sidecar the overlay adds, `e2e/sqlite-sidecar`) and the fake's chats before each test. Needs `kind`, `docker` and `kubectl` on `PATH` and Docker running.

The cluster is reused if it already exists, and deleted at the end only if the run created it; set `E2E_KEEP_CLUSTER` to any value to keep it (even `0` or `false` keep it). Its kubeconfig is written to `e2e/smoke/build/kind-split-e2e.kubeconfig`, so your own kubeconfig and current context are left alone. A plain `./gradlew test` or `./gradlew check` never runs the smoke tests.

Don't run two smoke runs at once, even from different worktrees: they share the `split-e2e` cluster and the `:e2e` image tags, and each run deletes the namespaces it finds left over from earlier runs, so a second run breaks the first.

### Smoke tests under Docker Compose

```bash
./gradlew :e2e:smoke:composeTest
```

Runs the same smoke specs as `:e2e:smoke:test`, against `e2e/compose/compose.yaml` instead of kind: the bot built natively from the root `Dockerfile`, the fake Telegram server, and a `sqlite` service (`e2e/sqlite-sidecar`) on the bot's volume, through which the run resets the bot's database before each test. The run uses its own Compose project `split-e2e-compose` and image tag `split-telegram-bot:e2e-compose`, so it never touches the kind suite's state, and it starts and ends with `docker compose down -v`. Needs Docker running with the `docker compose` plugin. Like the kind suite, `./gradlew check` and `./gradlew build` never run it.

Each task picks its runtime through the system property `split.e2e.target` (`kind` or `compose`); a spec run from the IDE needs it set too.

### The amd64 image for the VPS

The Dockerfile's build stage runs natively on the build host and cross-compiles for the target platform, so on an arm64 Mac this builds the VPS's linux/amd64 image without emulation:

```bash
docker buildx build --platform linux/amd64 -t split-telegram-bot:amd64 --load .
```

Only `linux/amd64` and `linux/arm64` are supported; any other platform fails before compiling. The Dockerfile needs BuildKit (Docker Desktop, or `docker-buildx` on Colima): the legacy builder can't parse its `FROM --platform=$BUILDPLATFORM`.

## Running as a live/test bot

This runs the actual bot process, polling real Telegram for updates — useful for manually verifying a change end-to-end.

### 1. Create a bot with BotFather

In Telegram, message [@BotFather](https://t.me/BotFather), send `/newbot` (or reuse an existing test bot you already own), and copy the token it gives you. Keep it secret — anyone with the token can control the bot.

### 2. Set environment variables

The app reads these env vars directly — nothing loads `.env` automatically, so export them in your shell first:

```bash
export TELEGRAM_BOT_TOKEN="<token from BotFather>"
export TELEGRAM_BOT_USERNAME="<bot's @username, without the @>"
export SPLIT_DB_PATH="./split-manual-test.db"
```

`TELEGRAM_BOT_USERNAME` is used to build the "Add me to a group" deep link shown when someone messages the bot directly instead of adding it to a group.

`SPLIT_DB_PATH` points at a local SQLite file; if you skip it, the bot falls back to `./split-dev.db`. Either way the file is created and migrated automatically on startup — you don't need to set it up yourself. Point it at a throwaway path so you don't pollute your real dev database.

A relative `SPLIT_DB_PATH` resolves against the directory you run `cargo` from.

If you keep these values in a `.env` file at the project root instead (gitignored, so it's safe to keep real values there), load it into your shell before running:

```bash
set -a; source .env; set +a
```

### 3. Run the bot

```bash
cargo run --release --bin split-telegram
```

You should see `Bot started, polling for updates...`. Leave it running in the foreground.

### 4. Seed a test scenario (optional)

Most flows are only really testable with more than one member, and you're the only real Telegram
user in your own test chat. Rather than recruiting accounts, apply a named scenario:

```bash
cargo run --bin seed -- -1001234567890 members
cargo run --bin seed -- list     # what's available
```

The first argument is your chat's id — the bot logs it on every command (`command "/help" chat=…`),
so message it once and copy it from there.

| Scenario | What it sets up | Useful for |
| --- | --- | --- |
| `members` | `@alice`, `@bobby`, `@carol` | `/split 90 dinner @alice @bobby`, `/expenses pending` |
| `expenses` | members + one expense per split type | `/expenses`, `/history`, `/balance`, `/delete` |
| `unbalanced` | debts arranged in a chain | `/settle_suggest`, `/settle` |
| `big-group` | eight members | how tables and keyboards hold up on long lists |

Scenarios build their state through the same `IdentityResolver` and repositories the bot uses, so
what they leave behind is what the bot itself would have written — and re-running is safe, since
anyone already present is left alone. The command reads `SPLIT_DB_PATH` exactly like the bot does.

In-flight splits aren't seedable, by design: a `split_flow_state` row is keyed by Telegram message
ids, so a fabricated one would point at messages that were never sent — a row with no table to look
at and no buttons to tap. Seed the members, then start the split yourself.

### 5. Stop and clean up

`Ctrl+C` to stop the poll loop, then delete the manual test database:

```bash
rm -f split-manual-test.db*
```

(Matches `SPLIT_DB_PATH` above — adjust if you used a different path. The default `*` glob also removes SQLite's `-wal`/`-shm` sidecar files.)

## License

GNU General Public License v3.0 — see [LICENSE](LICENSE).
