# Review of the vocabulary bot before wave 3

Two waves were built by separate agents. Each part works, but the same idea was often written
several times. This review looks at all of it together. What the bot sends, the JSON files and the
database schema did not change.

## In short

| | Before | After |
| -- | --: | --: |
| Lines, `learn/*/src` + `telegram/src/learn` + `main.rs` | 3,348 | 3,185 |
| Copies of the JSON contract structs | 3 | 1 |
| Hand-written enum-to-name mappings | 5 | 0 (one macro) |
| View structs that repeat a domain type | 6 | 0 |
| Copies of the day format / of `is_slug` | 3 / 2 | 1 / 1 |
| Names of commands, buttons and jobs in `main.rs` | 6 | 0 |
| Versions of "send each item" | 2 | 1 |
| `CardReview` instances in the running bot | 3 | 1 |
| Longest spec file for cards, lines | 730 | 339 |

The line count fell by little. The gain is that each rule now has one home.

| Lines | Before | After |
| -- | --: | --: |
| `learn/core/src` | 233 | 221 |
| `learn/miner/src` | 542 | 522 |
| `learn/distiller/src` | 477 | 391 |
| `learn/graph/src` | 978 | 851 |
| `telegram/src/learn` | 732 | 824 |
| `telegram/src/main.rs` | 386 | 376 |
| `learn/core/tests` | 281 | 74 |
| `learn/miner/tests` | 751 | 752 |
| `learn/distiller/tests` | 537 | 537 |
| `learn/graph/tests` | 1171 | 1175 |
| `telegram/tests/specs/learn` | 1719 | 1837 |
| `telegram/tests/specs/support` | 1572 | 1780 |
| `e2e/smoke/src/main` | 979 | 1066 |
| `e2e/smoke/src/smoke` | 628 | 619 |

Test code grew, mostly from the readable view, the journey and the specs that moved in from `learn/core`.

## The flow

`flow.mmd`

```text
 ┌───────────────────────┐
 │  Claude Code session  │
 └───────────┬───────────┘
             │
             │
             ▼
  ┌─────────────────────┐
  │  learn-mine: finds  │
  │      questions      │◄─────╮
  └──────────┬──────────┘      │
             │                 │
      mined-day.json           │
             ▼                 │
   ┌──────────────────┐        │
   │  learn-distill:  │        │
   │   Claude names   │   terms.json
   │     concepts     │        │
   └─────────┬────────┘        │
             │                 │
    distilled-day.json         │
             ▼                 │
┌────────────────────────┐     │
│  learn-import: stores  │     │
│        the day         ├─────╯
└────────────┬───────────┘
             │
             │
             ▼
    ╭────────────────╮
    │╰──────────────╯│
    │  SQLite graph  │
    ╰────────┬───────╯
             │
             │
             ▼
  ┌─────────────────────┐
  │  concept_rank: one  │
  │    order for all    │
  └──────────┬──────────┘
             │
             │
             ▼
 ┌───────────────────────┐
 │  Digest: a concept a  │
 │        message        │
 └───────────┬───────────┘
             │
      owner taps Keep
             ▼
   ┌──────────────────┐
   │  Card made next  │
   │     morning      │
   └─────────┬────────┘
             │
             │
             ▼
 ┌──────────────────────┐
 │  Card sent when due  │◄─────╮
 └───────────┬──────────┘      │
             │                 │
    owner taps a grade         │
             ▼                 │
 ┌───────────────────────┐     │
 │  Next due day: 1 3 7  │     │
 │         16 35         ├─────╯
 └───────────────────────┘
```

`concept_rank` is the one read model: the digest order, `/rank` and the choice of new cards all
read it. Keep it that way; a new surface such as `/map` should read it too.

## Structure

Before:

`structure-before.mmd`

```text
                                                                                        ┌───────────────┐
                                                                    ╭──────────────────►│  TelegramApi  │
                                                                    │                   └───────────────┘
                                                                    │
                                                                    │
                                                                    │
                              ┌───────────────────────┐             │
┌────────────────────────┐    │    digest, review,    │             │                 ┌───────────────────┐
│  main.rs: names every  │    │   rank: each sends,   │             │  copied into    │                   │
│  command, prefix and   ├───►│  redraws and answers  ├─────────────┤  view structs   │  learn-core html  │
│          job           │    │        by hand        │             ├────────────────►│                   │
└────────────────────────┘    └───────────────────────┘             │                 └───────────────────┘
                                                                    │
                                                                    │
                                                                    │
  ┌────────────────────┐                                            │                ┌────────────────────┐
  │    learn-miner:    │                                            │                │    learn-graph:    │
  │  contracts copy 1  │                                            ╰───────────────►│  contracts copy 3  │
  └────────────────────┘                                                             └────────────────────┘



  ┌────────────────────┐
  │  learn-distiller:  │
  │  contracts copy 2  │
  └────────────────────┘
```

After:

`structure-after.mmd`

```text
                                                                                     ┌─────────────┐
    ┌───────────┐        ┌─────────────────┐    ┌────────────────────────┐           │             │         ┌───────────────┐
    │  main.rs  ├───────►│  learn install  ├───►│  digest, review, rank  ├─┬─┬──────►│  OwnerChat  ├────────►│  TelegramApi  │
    └───────────┘        └─────────────────┘    └────────────────────────┘ │ │       │             │         └───────────────┘
                                                                           │ │       └─────────────┘
                                                                           │ ╰───────────────────────────╮
  ┌───────────────┐                                                        │                             │   ┌───────────────┐       ┌───────────────────────┐
  │               │                                                        │       ┌─────────────────┐   ╰──►│               │       │      learn-core:      │
  │  learn-miner  ├──────────────────────────────────────────────────────╮ ╰──────►│  view.rs: HTML  ├──────►│  learn-graph  ├─┬─┬──►│  contracts, schedule  │
  │               │                                                      │         └─────────────────┘       │               │ │ │   └───────────────────────┘
  └───────────────┘                                                      │                                   └───────────────┘ │ │
                                                                         ╰─────────────────────────────────────────────────────╯ │
┌───────────────────┐                                                                                                            │
│  learn-distiller  ├────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
└───────────────────┘
```

The same drawing for lazydraw is `structure-after.ld.json`. Open it from the repo root, inside Herdr:

```bash
ldraw open docs/vocabulary-review/structure-after.ld.json
```

## Patterns

### A feature installs itself

`pattern-install.mmd`

```text
 ┌───────────┐     ┌─────────────────┐            ┌────────────────┐                   ┌─────────────┐
 │  main.rs  │     │  learn install  │            │  each feature  │                   │  Installed  │
 └───────────┘     └─────────────────┘            └────────────────┘                   └─────────────┘
       ┆ install(Learn)     ┆                              ┆                                  ┆
       ─────────────────────►                              ┆                                  ┆
       ┆                    ┆ empty routes and jobs        ┆                                  ┆
       ┆                    ──────────────────────────────────────────────────────────────────►
       ┆                    ┆                              ┆                                  ┆
       ┆                  ┌─────────────────────────────────────────────────────────────────────┐
       ┆                  │[loop] digest, review, rank                                          │
       ┆                  │ ┆ install(Learn, Installed)    ┆                                  ┆ │
       ┆                  │ ───────────────────────────────►                                  ┆ │
       ┆                  │ ┆                              ┆ adds its command, button, job    ┆ │
       ┆                  │ ┆                              ───────────────────────────────────► │
       ┆                  │ ┆                              ┆                                  ┆ │
       ┆                  └─────────────────────────────────────────────────────────────────────┘
       ┆ routes and jobs    ┆                              ┆                                  ┆
       ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                              ┆                                  ┆
       ┆                    ┆                              ┆                                  ┆
```

`main.rs` makes one call. A new feature is one new file and one entry in the list in
`telegram/src/learn/mod.rs`. The tests start the bot through the same call, so they now cover the
wiring that `main.rs` used to do by hand.

### One facade for the owner's chat

`pattern-chat.mmd`

```text
                                                                         ┌──────────────────┐
                                                                         │  send: html and  │
                                                                    ╭───►│     keyboard     ├─────╮
                                                                    │    └──────────────────┘     │
                                                                    │                             │
                                                                    │                             │
                                                                    │                             │
                                                                    │  ┌───────────────────────┐  │ ┌────────────────────────┐
┌─────────────┐                                    ┌─────────────┐  │  │  redraw: edit, log a  │  │ │  TelegramApi, owner's  │
│  A feature  ├─OwnerMessage: about, html, buttons►│  OwnerChat  ├──┤  │        failure        │  ├►│       chat only        │
└─────────────┘                                    └─────────────┘  ├─►│                       ├──┤ └────────────────────────┘
                                                                    │  └───────────────────────┘  │
                                                                    │                             │
                                                                    │                             │
                                                                    │                             │
                                                                    │ ┌────────────────────────┐  │
                                                                    │ │  answer or alert: end  │  │
                                                                    ├►│        the tap         ├──┤
                                                                    │ └────────────────────────┘  │
                                                                    │                             │
                                                                    │                             │
                                                                    │                             │
                                                                    │    ┌───────────────────┐    │
                                                                    ╰───►│  say: plain text  ├────╯
                                                                         └───────────────────┘
```

Handlers no longer carry a chat id: the guard only lets the owner's private chat through, so
`OwnerChat` is the only place that needs to know it.

### One delivery function

`pattern-delivery.mmd`

```text
                               ┌────────────────────────┐
                               │                        │
                          ╭───►│  send_each: next item  │◄────╮
                          │    │                        │     │
                          │    └────────────┬───────────┘     │
                          │                 │                 │
                          │                 │                 │
                          │                 ▼                 │
                          │           ┌───────────┐           │
                          │           │  Send it  │           │
                          │           └─────┬─────┘           │
                          │                 │                 │
                          │                 │                 │
                          │                 │                 │
          ╭───────────────┼─────────────────┴┬────────────────┼────────────────╮
          │               │                  │                │                │
          │               │                  │                │                │
          │               │                  │                │                │
          │               │                  │                │                │
      accepted            │          message rejected         │          anything else
          │               │                  │                │                │
          │               │                  │                │                │
          │               │                  │                │                │
          ▼               │                  │                │                ▼
┌───────────────────┐     │                  ▼                │     ┌─────────────────────┐
│  on_sent: digest  │     │        ┌────────────────┐         │     │  Log, stop, return  │
│    confirms it    ├─────╯        │  Log, skip it  ├─────────╯     │      the error      │
└───────────────────┘              └────────────────┘               └──────────┬──────────┘
                                                                               │
                                                                               ├────────────────────────────╮
                                                                               ▼                            ▼
                                                                   ┌───────────────────────┐    ┌───────────────────────┐
                                                                   │  Digest: job retries  │    │  Cards: stay due for  │
                                                                   │       in 10 min       │    │        /review        │
                                                                   └───────────────────────┘    └───────────────────────┘
```

## The life of a concept

`concept-life.mmd`

```text
                             ╭───◯───╮
                             │   ●   │
                             ╰───◯───╯
                                 │
                             imported
                                 ▼
                          ╭─────────────╮
                          │  Candidate  │
                          ╰──────┬──────╯
                                 │
                                 │
                                 │
                                 ├─────────────────────────────────╮
                                 │                                 │
                                 │                                 │
                         tap Keep│                            tap Know it
                                 │                                 │
      ╭─────────tap Skip─────────┤                                 │
      ▼                          ▼                                 ▼
╭───────────╮               ╭────────╮                        ╭─────────╮
│  Skipped  │               │  Kept  │                        │  Known  │
╰───────────╯               ╰────┬───╯                        ╰─────────╯
                                 │
                      card made next morning
                                 ▼
                          ╭────────────╮
                          │  InReview  ├─Again, Good, Easy─╮
                          │            │◄──────────────────╯
                          ╰────────────╯
```

The digest's buttons stay active, so any decision can be changed later. A concept that stops being
Kept keeps its card and its step, and continues from there if it is kept again.

## File by file

### `learn/core`

| File | Responsible for | What was wrong, what changed |
| -- | -- | -- |
| `contracts.rs` | the JSON the three commands exchange | **New.** Was defined in miner, distiller and graph, with different number types. Pattern: one published language. The crates no longer re-export it. |
| `day.rs` | reading and writing a day | **New.** The format was in three places. |
| `slug.rs` | what a slug is | **New.** Was in two places. |
| `named.rs` | a macro: an enum and its stored names | **New.** Replaces five hand-written pairs of `match`. I dropped the unused `Hash` it derived. |
| `schedule.rs` | steps, grades, daily limits | The digest size (5) moved here from SQL code, beside the card limit. Counts are `u32`, which removed two casts. |
| `html.rs` | – | **Removed.** Presentation in a domain crate; see `view.rs`. `render_neighbourhood` had no caller. |

### `learn/miner`

| File | Responsible for | What was wrong, what changed |
| -- | -- | -- |
| `mine.rs` | the order of the steps | Had five jobs in 185 lines; now 49. The set of "copied" lines and the `already_seen` flag became one question: is this message new, and from today? |
| `transcript_files.rs` | finding and reading files | Split from `mine.rs`. |
| `exchanges.rs` | questions with their answers | Split from `mine.rs`. |
| `mentions.rs` | counting known terms | Now also holds the running count, as `MentionCounter`. |
| `transcript.rs` | what kind of message a line is | The JSON shape and the tag stripping moved out. |
| `wire.rs` | the JSON shape of a transcript line | Split from `transcript.rs`. |
| `hidden_text.rs` | removing pasted and system text | Split from `transcript.rs`. |
| `question.rs` | is this a question? | Fine as it was. |

### `learn/distiller`

| File | Responsible for | What was wrong, what changed |
| -- | -- | -- |
| `distilling.rs` | merging Claude's answer into concepts | Two parallel lists (exchanges, slugs) were zipped again in each function; now one list of pairs. |
| `response.rs` | reading and checking Claude's answer | Uses the shared slug rule. |
| `prompt.rs`, `claude.rs` | the prompt; running Claude | Fine as they were. |

### `learn/graph`

| File | Responsible for | What was wrong, what changed |
| -- | -- | -- |
| `concepts.rs`, `cards.rs`, `digests.rs` | one repository each | The list of concept columns, which must match `to_concept`, was written three times; now one constant. The digest size is a parameter. |
| `distilled_day.rs` | checking the slugs of a file | Its structs moved to core. |
| `import.rs` | loading a day in one transaction | Fine as it was. |
| `edges.rs`, `sightings.rs`, `reviews.rs`, `daily_runs.rs`, `columns.rs`, `error.rs` | one table or helper each | Only the shared names changed. |

### `telegram/src/learn`

| File | Responsible for | What was wrong, what changed |
| -- | -- | -- |
| `mod.rs` | what a feature needs, and `install` | See the first pattern. |
| `chat.rs` | talking to the owner | **New.** See the second and third patterns. |
| `view.rs` | domain types to HTML, and the 1,000-character cut | **New.** Moved from `learn/core`; draws `Concept`, `Card` and `RankedConcept` directly. |
| `settings.rs` | the two environment variables | **New.** Both were parsed by the same code in two files. |
| `owner.rs` | only the owner gets through; routing | Settings moved out. `OwnerCommand` was a struct around one string; handlers now get the string. |
| `digest.rs` | the digest and its buttons | A tap no longer reads the entry a second time to learn what it just wrote. |
| `review.rs` | making, sending and grading cards | Button labels and the grade line under a card share one function; the `GRADES` table is gone. |
| `rank.rs` | `/rank` | Its mapping struct is gone. |
| `daily.rs` | running a job once a day | Settings moved out. |

### Tests

* `telegram/tests/specs/learn/journey.rs` is new: a question in a transcript becomes a concept, then
  a card, then "25% known" in `/rank`, told as one chat.
* `w.readable_chat()` and the smoke suite's `dm.readable()` show messages as the owner sees them. An
  unknown tag is an error, so nothing is hidden. The two are separate copies because the e2e modules
  may not import bot code.
* The smoke specs call `letTheDailyJobsRun()` instead of saying "good morning" in a group, and tap
  a message by its heading.
* `card_review.rs` is split into `card_sending.rs` and `card_grading.rs`; helpers are in
  `support/cards.rs`. Specs that called a job directly now run it through the bot and check the
  same outcome in `daily_run`.
* The HTML specs moved from `learn/core` to `telegram/tests/specs/learn/view.rs`. Only the two
  specs for the removed `render_neighbourhood` are gone.
* `a_learn_button_nobody_handles...` used a card button as its example of an unknown one, which only
  worked because cards were not wired in that test. It now uses `learn:map:...`.

## Small changes in behaviour

* `learn-distill` now refuses a mined file whose `day` is not a date. `learn-import` now requires
  `asked_at` and refuses negative counts. The contract always said so, and the commands before
  them in the pipeline always write valid values.
* When Telegram can't be reached during the digest, the log names the concept it stopped at, in
  addition to the job's own error line.

## Left as it is

* **`CHOICES` in `digest.rs`.** Its names (`keep`) differ from the stored ones (`kept`), and buttons
  in old messages carry them. It is a real table, not a duplicate.
* **The flag parsing in the three commands.** A shared helper would put file reading and an error
  library into `learn-core`, to save about ten lines in two places. Worth another look if
  wave 3 adds a fourth command.
* **`EdgeKind` spells its names twice**, for the database and for JSON. It is the only enum in both.
* **`neighbours()` and `list_by_concept()`** are used only by tests today. `/map` (PST-39) needs the
  first.

## For the owner to decide

**Repository traits.** All seven have one implementation in the same file, and nothing replaces them
in tests, which use a real in-memory SQLite.

* Remove them: seven fewer names, no repeated signatures, and no trait to import before calling a method.
* Keep them: the same style as the split bot. There the traits earn their place, because they
  live in `core` and the SQL lives in `storage`; here both are in one file.

I would remove them, but it departs from the repo's convention, so I left them.

## Ideas from ax

* **Glossary with words to avoid**: written, in `learn/CONTEXT.md`.
* **Stages and a watermark**: mine, distil and import are stages, and `daily_run` already remembers
  what is done for a day. The nightly job in wave 3 should record its stages the same way instead of
  inventing a second mechanism.
* **A better goal than "card on the last step"**: a concept is learned when the owner stops asking
  about it. The `sighting` table can already show that.
* **Later**: ax reads the same transcripts into a graph, so the miner could read from ax instead of
  parsing the files itself.
