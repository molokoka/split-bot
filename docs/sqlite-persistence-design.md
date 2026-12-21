# SQLite persistence layer — design

## Purpose

Give the core domain module (`split-core`) durable storage, backed by
SQLite as already committed to in the
[Telegram bill-splitting bot design](telegram-split-bot-design.md).
This spec covers the storage architecture and the reasoning behind its
library/schema choices — not the Telegram adapter, which is a separate
piece of work.

## Architecture

A Cargo crate, `storage` (`split-storage`), sits alongside `core` (`split-core`):

```
core     — pure domain (entities, balances, debt simplification, settling)
           + repository traits (ports), see core/src/repositories.rs
storage  — rusqlite-backed repository implementations (adapters)
           + Flyway-compatible migrations, see storage/migrations
```

`storage` depends on `core`. Nothing in `core` depends on `storage` or
rusqlite — this preserves the "core has no I/O coupling" property the bot
design already establishes, and keeps the same core reusable if storage is
ever swapped or a second platform adapter is added.

`PlatformDirectory` (one of the ports) resolves `PlatformIdentity` /
`PlatformGroupLink` rows — used by adapter code to map an external
platform ID to a core `MemberId`/`GroupId`. Not used by any
balance/settlement logic.

Each repository method is a plain blocking call. The bot handles one update
at a time on a single thread, so there is nothing for a blocking write to
stall; an async runtime would add weight without buying concurrency.

`ExpenseRepository::create` is the one place that translates between the
core's aggregate shape (`Expense` holding `shares: Vec<ExpenseShare>`)
and the two normalized tables it's split across.

## Schema

The migrations in `storage/migrations` — the same `V1`…`V3` scripts Flyway
ran for the Kotlin bot, byte for byte — are the source of truth, not this doc. Notable choices that
aren't obvious from reading the SQL:

- The `group_` table is named with a trailing underscore because `GROUP`
  is a SQL reserved word; the Rust type stays `Group`.
- Money is stored as `INTEGER` cents (minor units), not `REAL` or `TEXT` —
  see "Money encoding" below.
- The active-rows indexes (e.g. on `expense`, `settlement`) are partial,
  filtered to `WHERE deleted_at IS NULL` — every hot-path query excludes
  soft-deleted rows, so there's no reason to index the deleted ones too.
- The migration runner (`storage/src/migrations.rs`) is hand-written but
  records each script in Flyway's own `flyway_schema_history` layout and
  checksum, so the smoke suite's reset (which keeps that table) still works
  and a rollback to the Kotlin image still validates the history.

## Money encoding

`core` holds `Expense::amount` / `ExpenseShare::share_amount` /
`Settlement::amount` as integer cents (`Cents = i64`). Amounts a person
types arrive in the bot as decimals and are converted to cents where the
Kotlin bot used to hand them to storage, deliberately without rounding: an
amount with more than 2 decimal places fails loudly at that point instead
of silently truncating money.

## Connection management

`storage/src/database.rs` opens the connection (WAL journal mode,
`synchronous=NORMAL`, foreign keys enforced, a busy timeout) and runs the
migrations before returning it — read that file rather than this doc for
the exact settings. The path comes from
`SPLIT_DB_PATH` (env var), so tests and prod never share a file. SQLite
serializes writes regardless of connection-pool size, so a single
connection is sufficient at this traffic level; WAL is what lets reads
proceed without blocking on an in-flight write.

## Transactions

Every multi-row write goes through exactly one transaction inside the
repository method that performs it — e.g. `ExpenseRepository::create`
inserts the `expense` row and all `expense_share` rows together, so a
partial write (which would corrupt balance calculations) can't happen.
Adapter code never issues raw SQL and never spans a transaction across
two repository calls.

## Testing

Repository tests use a real temp-file SQLite database per test (see
`test_database` in `storage/tests/common/mod.rs`), migrated through the
production migration path. Each connection to `:memory:` is its own
separate database, which is an easy way to write tests that silently pass
against an empty DB when two connections are in play; a temp file
sidesteps that and exercises the exact path production uses. The
`telegram` specs share one `Rc<Connection>` per test, so they use
`:memory:` safely. A fixture written by the Kotlin bot
(`storage/tests/fixtures/kotlin-v3.db`) checks the Flyway checksums. See
`test-fixture-conventions.md` for how fixtures are built on top of this.

## Deployment

See `vps-deployment-design.md` for the current target, where a nightly
service backs up the SQLite file with `sqlite3 <path> ".backup <dest>"`,
not a raw file copy, so a backup never captures a mid-write state.

## Out of scope for this spec

- The Telegram adapter module itself (command parsing, keyboards) — a
  separate piece of work that consumes these repository traits and
  `PlatformDirectory`.
- Connection pooling — a single rusqlite `Connection` is sufficient at current expected load; revisit only if
  contention is observed.
- Multi-currency conversion, WhatsApp adapter — already out of scope per
  the bot design.
