# Vocabulary bot: implementation plan

Linear project: `vocabulary bot` (PST-33 to PST-39).

The split bot becomes a personal bot that mines my Claude Code sessions every day, proposes the
concepts I asked about, and trains the ones I keep with spaced cards. The split code stays in
place and keeps working; everything new lives in crates under `learn/`.

## Pipeline

```
Mac, nightly                                   VPS
~/.claude/projects/*.jsonl
   │ learn-mine      (no AI)
   ▼
mined-day.json
   │ learn-distill   (claude -p)
   ▼
distilled-day.json ── ssh ──▶ learn-import ──▶ SQLite graph ──▶ bot: digest, cards, /rank, /map
terms.json         ◀─ ssh ──  (import prints the term list)
```

## Crates

| Crate | Path | Holds | I/O |
| -- | -- | -- | -- |
| `learn-miner` | `learn/miner` | transcript reading, question filter, mention counting, bin `learn-mine` | reads files |
| `learn-distiller` | `learn/distiller` | prompt, response parsing, merging, bin `learn-distill` | runs `claude -p` |
| `learn-graph` | `learn/graph` | concept, edge, sighting, card and review repositories, import, ranking, bin `learn-import` | SQLite |
| `learn-core` | `learn/core` | the contracts below as Rust types, days, slugs, daily limits, review scheduling | none |

The commands talk through the JSON files below. Their structs live once, in `learn_core::contracts`,
and the bot renders its HTML in `telegram/src/learn/view.rs`. `learn/CONTEXT.md` holds the words we use. The V4 migration goes
into the existing `storage` crate, because the bot has one database and one migration history.

## Contracts

Days are UTC dates. A slug is the concept's identity: lowercase, letters, digits and hyphens
(`lock-file`, `declare-module`).

### `mined-day.json` (miner → distiller)

```json
{
  "day": "2026-12-26",
  "exchanges": [
    {
      "session_id": "dcc393c1-63ec-4964-a20b-1498d3736118",
      "project": "/Users/swietique/workspace/split/main",
      "position": 3,
      "asked_at": "2026-12-26T18:30:52Z",
      "question": "what is lock file ?",
      "answer": "A lock file records the exact version of every package..."
    }
  ],
  "mentions": [
    { "slug": "lock-file", "session_id": "dcc393c1-...", "project": "/Users/...", "count": 4 }
  ]
}
```

* `project` is the `cwd` of the transcript line.
* `position` is the index of the exchange among the kept exchanges of its session, from 0.
* `answer` is the assistant's text blocks up to the next message I typed, joined, cut at 6,000
  characters.
* `mentions` is empty when no term list is given.

### `terms.json` (import → miner and distiller)

```json
{ "terms": [ { "slug": "lock-file", "term": "lock file" } ] }
```

### `distilled-day.json` (distiller → import)

```json
{
  "day": "2026-12-26",
  "concepts": [
    {
      "slug": "lock-file",
      "term": "lock file",
      "definition": "A file that records the exact version of every installed package.",
      "example": "package-lock.json in mobile/ pins zod to one version.",
      "difficulty": 2,
      "sightings": [
        { "session_id": "dcc393c1-...", "project": "/Users/...", "asked_at": "2026-12-26T18:30:52Z" }
      ],
      "edges": [ { "kind": "asked_after", "target": "npm-ci" } ]
    }
  ],
  "mentions": [
    { "slug": "lock-file", "session_id": "dcc393c1-...", "project": "/Users/...", "count": 4 }
  ]
}
```

* `difficulty` is how many times I asked about the concept that day.
* An edge `{kind: asked_after, target: X}` on concept B means I asked about B right after X.
* Edge kinds: `asked_after` now; `prerequisite_of` and `contrasts_with` come in step 7.
* A concept that matches an entry of `terms.json` reuses that slug.
* `mentions` is copied from the mined file.

## Schema (V4)

| Table | Columns | Notes |
| -- | -- | -- |
| `concept` | slug (unique), term, definition, example, difficulty, status, created_day | status: `candidate`, `kept`, `skipped`, `known` |
| `edge` | source, target, kind | unique per (source, target, kind) |
| `sighting` | concept, session_id, project, day, kind, count | kind: `asked`, `mentioned`; unique per (concept, session_id, day, kind) |
| `card` | concept, kind, front, back, step, due_day, created_day | kind: `recognition`, `production`, `contrast` |
| `review` | card, reviewed_at, grade | grade: `again`, `good`, `easy` |

V5 adds two tables:

| Table | Columns | Notes |
| -- | -- | -- |
| `digest_entry` | day, position, concept, confirmed | unique per (day, position); one row per concept picked for a day, five at most; confirmed: `1` once Telegram accepted that concept's message, else `0` |
| `daily_run` | job, day | unique per (job, day); a row means the job is done for that day, for `digest` that every concept of that day was confirmed or rejected by Telegram |

View `concept_rank`, one row per concept:

| Column | Meaning |
| -- | -- |
| usage | sum of sighting counts, with the number of distinct projects and days beside it |
| connections | number of edges touching the concept |
| familiarity | 0 to 1: `known` is 1, a concept with cards is its best card's step over the last step, anything else is 0 |
| priority | higher when usage and connections are high and familiarity is low |

Importing the same file twice leaves the database unchanged. A re-import never lowers a
concept's status or overwrites my decisions.

## Scheduling rules

* Steps are 1, 3, 7, 16 and 35 days.
* `good` moves a card one step forward, `easy` two, `again` back to the first step.
* A card on the last step stays there.
* At most 5 new cards a day, taken from the top of `concept_rank` among `kept` concepts.

## Telegram

* Messages are rich messages in the `html` form of `InputRichMessage`.
* Buttons go in `reply_markup` as an inline keyboard, the way the bot already sends them.
* Digest: one message per candidate, five a day at most, buttons Keep / Skip / Know it.
* Card: the question, then the answer in `<tg-spoiler>`, buttons Again / Good / Easy.
* The bot answers one Telegram account, set by an environment variable.

## Waves and worktrees

Each track is a worktree beside `main/` with one agent. Tracks in a wave touch different
directories. The only shared file is the root `Cargo.toml` (`members`), a one-line conflict.

### Wave 1: no dependencies between tracks

| Track | Worktree and branch | Issue | Builds |
| -- | -- | -- | -- |
| A | `vocab_miner` | PST-33 | `learn/miner` |
| B | `vocab_distiller` | PST-34 | `learn/distiller` |
| C | `vocab_graph` | PST-35 | `learn/graph`, `storage/migrations/V4` |
| D | `vocab_telegram_html` | part of PST-36, PST-37 | `learn/core`, the `html` rich message in `telegram/src/api.rs`, the fake Telegram |

#### Track A: miner

* `learn-mine --day 2026-12-26 [--terms terms.json] [--projects-dir DIR]` prints `mined-day.json`.
* Reads every `*.jsonl` directly under each project directory. Lines carry `type`, `timestamp`,
  `sessionId`, `cwd`, `isSidechain`, `isMeta`, `promptSource`, and `message.content` as a string
  or a list of blocks (`text`, `tool_use`, `tool_result`).
* A kept question is a message I typed that reads as a question: it has a question mark or an
  asking phrase (what is, why, explain, how does, difference between, don't get it).
* Dropped: sidechain and meta lines, tool results, slash commands and their output, text inside
  `<pasted_content>` and `<system-reminder>` tags, editor review comments ("Code review comments
  from my editor"), questions longer than 1,500 characters.
* Mentions: case-insensitive whole-word matches of each term in my messages and the assistant's
  text, counted per session.
* Tests: fixture transcripts written by hand in the crate, one behaviour per test.

#### Track B: distiller

* `learn-distill --mined mined-day.json [--terms terms.json]` prints `distilled-day.json`.
* The call to `claude -p` sits behind a trait, so tests feed recorded responses and never start
  Claude.
* The prompt asks for JSON only. A response that isn't valid, or misses a field, is an error
  with the offending text, not a silent skip.
* Several questions about one concept merge into one entry; `difficulty` counts them.
* `asked_after` comes from `position` within a session: the concept of exchange n points at the
  concept of exchange n-1 when they differ.
* An empty mined day gives an empty distilled day without calling Claude.

#### Track C: graph storage, import, ranking

* Migration `V4__add_vocabulary_graph.sql` and its entry in `storage/src/migrations.rs`, with all
  five tables and the `concept_rank` view.
* `learn-graph` repositories for concepts, edges and sightings, on the same `rusqlite`
  connection style as `storage`.
* `learn-import --db PATH < distilled-day.json` loads the day and prints `terms.json`.
* A neighbours query: the concepts one edge away from a slug, with the edge kind.
* Tests: import, import twice, status survives a re-import, neighbours, ranking order on a small
  fixture graph.
* Not in this track: the Dockerfile and the VPS wiring (step 6).

#### Track D: HTML messages and pure logic

* `InputRichMessage` gains the `html` form next to `blocks`; exactly one is sent.
* The fake Telegram (`e2e/fake-telegram`) accepts and records `html` rich messages, sent and
  edited, so smoke specs can assert on them.
* Check in the official Bot API docs how a sent rich message is edited, and record the answer in
  the hand-off. Steps 4 and 5 depend on it.
* `learn-core`: the scheduling rules above as pure functions, and renderers that turn plain
  structs into HTML for the digest, a card, the rank table and a term's neighbours. All text is
  escaped.
* Don't run `./gradlew :e2e:smoke:test`: worktrees share one Compose project. `./gradlew check`
  is enough here.

### Wave 2: after wave 1 is merged into `main`

| Track | Worktree and branch | Issue | Builds |
| -- | -- | -- | -- |
| E | `vocab_digest` | PST-36 | daily digest, Keep / Skip / Know it, `/rank`, owner-only guard, smoke spec |
| F | `vocab_review` | PST-37 | card creation, due cards, `/review`, grading, smoke spec |

Both wire `learn-graph` and `learn-core` into `telegram`. E owns `telegram/src/learn/digest.rs`,
F owns `telegram/src/learn/review.rs`; both add lines to `main.rs`.

### Wave 3: after wave 2 is merged

| Track | Worktree and branch | Issue | Builds |
| -- | -- | -- | -- |
| G | `vocab_unattended` | PST-38 | launchd job, catch-up, `learn-import` in the image, alert on failure, backup check, whole-loop e2e test |
| H | `vocab_graph_cards` | PST-39 | prerequisite and contrast edges in the distiller, contrast and reverse cards, `/map` |

## Rules for every track

* Test first. Finish with `cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check`; add `./gradlew check` when Kotlin changed.
* No commits, pushes or merges. Leave the changes in the worktree for review.
* No new code comments (see `CLAUDE.md`).
* Stay inside the track's directories. If a contract above has to change, stop and say so
  instead of changing it alone.
* End with a short hand-off: what was built, what was checked, what is open.
