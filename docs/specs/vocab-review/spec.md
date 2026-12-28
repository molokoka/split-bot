# Cards and review for the vocabulary bot
Status: ready for build
Size: medium, because it adds a few behaviours in one area (cards) on top of a schema, schedule and message format that already exist

Linear: PST-37. Plan: [docs/vocabulary-bot-plan.md](../../vocabulary-bot-plan.md), track F. Reviewed and approved by the
lead agent on 2026-12-28; the decisions are under [Open questions](#open-questions).

## Intent  (agreed)
As the bot's only owner, I want every concept I keep to come back as a card on a widening schedule, so that I remember
it instead of asking about it again.

What the chat looks like. First the card, then the same message after a tap on Good:

```
#12 bot:
     <p><b>What is “lock file”?</b></p>
     <p><tg-spoiler>A file that records the exact version of every installed package.<br>package-lock.json pins zod.</tg-spoiler></p>
     [Again] [Good] [Easy]

#12 bot:
     <p><b>What is “lock file”?</b></p>
     <p><tg-spoiler>A file that records the exact version of every installed package.<br>package-lock.json pins zod.</tg-spoiler></p>
     <p>Good · next review 2026-12-31</p>
```

## Out of scope  (agreed)
- The owner-only guard, the once-a-day trigger, the digest and `/rank`: track `vocab_digest` (PST-36). See
  [What this track expects from vocab_digest](#what-this-track-expects-from-vocab_digest).
- Contrast and reverse cards (PST-39).
- Any migration: the V4 `card` and `review` tables and the `concept_rank` view are enough as they are, and V5 belongs to
  `vocab_digest`.
- Undoing or correcting a grade, editing a card's text, statistics.

## What this track expects from vocab_digest  (agreed)
`vocab_digest` is merged; this section was checked against its code in `telegram/src/learn/`. Like `digest.rs` and
`rank.rs`, `telegram/src/learn/review.rs` offers one function per handler, each built from the shared `Learn`:

```rust
pub const CARDS_JOB: &str = "cards";
pub const CALLBACK_PREFIX: &str = "card";

pub fn job(learn: &Learn) -> DailyJob;
pub fn command(learn: &Learn) -> OwnerCommandHandler;
pub fn tap(learn: &Learn) -> OwnerTapHandler;
```

They wrap a private `CardReview` with `send(today) -> BotResult<JobOutcome>`, `review(&OwnerCommand)` and
`grade(&OwnerTap)`. `Learn` holds `db`, `telegram_api`, `clock` and `owner_id`.

The three wiring lines in `main.rs`:

```rust
.on_command("review", review::command(learn))                      // OwnerRoutes
.on_callback(review::CALLBACK_PREFIX, review::tap(learn))          // OwnerRoutes
.every_day(review::CARDS_JOB, daily_hour, review::job(learn))      // DailyJobs, after the digest
```

| ID | What this track relies on |
|----|---------------------------|
| E1 | **Module.** `telegram/src/learn/mod.rs` has `Learn`, `Clock` and already `pub mod review;`. `review.rs` exists and is empty; this track fills it. |
| E2 | **Guard.** `OwnerRoutes` calls `review` and `grade` only for the owner in the owner's private chat. They do no check of their own. |
| E3 | **`/review`.** It arrives as an `OwnerCommand`. Only `chat_id` is read; `args` is ignored. |
| E4 | **Taps.** `owner::callback_data("card", "7:good")` makes the button data `learn:card:7:good`, and `OwnerTap::data` is `7:good`. The owner routes run before the split router, so no card tap reaches the split flow. |
| E5 | **Trigger.** `DailyJobs::run_due` runs at the end of every polling round. It calls the job with the current UTC date from `LEARN_DAILY_HOUR` (UTC, default 7) on, in registration order, so after the digest, on the bot's own thread and with no database transaction open. A failing or panicking digest does not stop the cards. |
| E6 | **Outcome.** `Done` records the day, so the job is not called again that day, also after a restart. An error means it is called again after 10 minutes. `send` returns `Done` once it has run, also when nothing was due, when Telegram rejected a card and when the job stopped early (R14). It returns an error only when the database fails before anything is sent. It never returns `NothingYet`. |
| E7 | **Owner's chat.** The owner's private chat id is `Learn::owner_id`, from `TELEGRAM_OWNER_ID`. |
| E8 | **Statuses.** Keep, Skip and Know it go through `ConceptRepository::set_status`, and can change after a card exists. The current status is the truth. |
| E9 | **Smoke run.** The compose file sets `TELEGRAM_OWNER_ID: "1"` (Alice) and `LEARN_DAILY_HOUR: "0"`. |
| E10 | **Shared edits, all already in `main`.** The `learn-core` and `learn-graph` dependencies of `telegram`, `BotError::Graph`, the Dockerfile change, and in the tests `World`'s clock, `learn()`, `owner_routes()`, `daily_jobs()`, `run_bot(...)` and `FakeTelegramApi`'s `fail_rich_send(nth, failure)` and `refuses_edits`. This track makes none of them. |

## Feature map  (agreed)
Source: [features.mmd](features.mmd)

```
                                                          ╭─ up to 5 new cards are made: create
                    ╭─ wait for the morning's cards NEW ──├─ a message per due card arrives: daily
                    │                                     ╰─ nothing due, no message: quiet
                    ├─ send /review NEW ──╭─ a message per due card arrives: review
open the bot chat ──┤                     ╰─ nothing due, it says so: empty
                    │                               ╭─ tap the hidden answer: spoiler
                    ├─ look at a card message NEW ──├─ tap Again, Good or Easy: grade
                    │                               ╰─ tap buttons on an old copy: stale
                    ╰─ look at the ranking ──── a graded concept is more familiar: rank
```

How to check it (all but `spoiler` run without Telegram; `World` stands for the test world in `telegram/tests/specs/support`):
- **create.** Keep 7 concepts, run the daily job. `cargo test -p learn-graph --test cards` and `cargo test -p split-telegram --test specs card_review`. The chat shows exactly 5 messages, for the 5 best ranked concepts.
- **daily.** Run the job on a day when two cards are due. Same command. The chat shows two messages, each with one question, one spoiler and the row `[Again] [Good] [Easy]`.
- **quiet.** Run the job with nothing due. The chat stays empty.
- **review.** Send `/review` with a card due. The chat shows the card.
- **empty.** Send `/review` with nothing due. The chat shows `Nothing to review today.`
- **spoiler.** On a phone, the answer is covered until tapped, before and after grading. By eye, once, after the first deploy.
- **grade.** Tap Good. The same message gets the result line and loses its buttons; `/review` then says there is nothing to review.
- **stale.** Send `/review` twice, grade the first copy, tap the second. An alert says it is already reviewed, and the second copy shows the same result.
- **rank.** Tap Good on a new card, then read `ConceptRepository::ranked()`, or send `/rank`. Familiarity goes from 0 to 0.25 and the concept's priority falls.
- **Whole path.** `./gradlew :e2e:smoke:test`, spec `CardReviewSmokeSpec`:
  1. `givenDueCard` puts in a kept concept with a card due today.
  2. Alice says something in a group chat. That ends the bot's long poll, and the daily jobs run in the same round.
  3. The card is in her private chat, without `/review`.
  4. She taps Good; the message shows the grade and loses its buttons.
  5. `/review` answers `Nothing to review today.`

Gotchas:
- An edited message does not prove the grade was stored: send `/review` afterwards, or read the ranking.
- `HttpTelegramApi` treats an error status on an edit as success, so a rejected edit is silent. The smoke spec reads the edited message back from the fake Telegram.
- The job runs once a day. A concept kept after it ran gets its card the next morning, and `/review` does not make one, so an empty chat right after Keep is correct.
- `Done` does not prove the cards arrived: a rejected card and a job that stopped early are only logged. Read the chat.
- Smoke: every table is reset between tests, so the cards job runs in the first polling round of each scenario, and only once. `givenDueCard` must be the scenario's first step. If the bot's 30 s poll happens to end between the reset and that insert, the job has already run and the card does not arrive; the window is the time of one insert.
- The smoke transcript replaces dates with `<date>`, so exact due days are proved in the Rust specs only.
- Worktrees share one Compose project: don't run the smoke suite while `vocab_digest` runs it.

## States  (agreed)
Source: [states.mmd](states.mmd). One card, from Keep onwards. A card has no last lesson: after 35 days it comes back every 35 days.

```
         ╭───◯───╮
         │   ●   │
         ╰───◯───╯
             │
       you tap Keep
             ▼
    ╭─────────────────╮
    │  Kept, no card  │
    ╰────────┬────────╯
             │
             │daily job [under 5 made today]
             ▼
      ╭────────────╮
      │  Card due  │◄──────────its day comes───────────╮
      ╰──────┬─────╯                                   │
             │                                         │
 same daily job or /review                             │
             ▼                                         │
  ╭─────────────────────╮                              │
  │  Card in chat with  ├─next daily job or /review─╮  │
  │       buttons       │◄──────────────────────────╯  │
  ╰──────────┬──────────╯               ╭──────────────╯
             │                          │
             │                          │
             │                          │
             ├──────────────────────────┼─────────────────────╮
      you tap a grade                   │                     │
             │                          │            you stop keeping it
             ▼                          │                     │
╭────────────────────────╮              │                     ▼
│  Card waiting for its  │              │              ╭─────────────╮
│          day           ├──────────────╯              │  Set aside  │
╰────────────────────────╯                             ╰──────┬──────╯
                                                              │
                                                              │
                                                              ▼
                                                          ╭───◯───╮
                                                          │   ◉   │
                                                          ╰───◯───╯
```

The pairs that are not drawn:

| In state | What happens | Result |
|----------|--------------|--------|
| Kept, no card | the daily job, no free place left today | stays; tried again tomorrow |
| Kept, no card | `/review` | nothing: `/review` never makes cards |
| Waiting for its day | the daily job or `/review` | not sent |
| Waiting for its day | a tap on an older copy that still has buttons | refused with an alert, that copy is brought up to date |
| Card due | a tap on an older copy that still has buttons | counts as today's grade |
| Card due | the send failed, or the job stopped before this card | stays due; `/review` or tomorrow's job sends it |
| Kept, no card / Waiting / Card due | you stop keeping the concept | Set aside |
| Set aside | the daily job or `/review` | not sent, no card made |
| Set aside | a tap on a copy that still has buttons | refused with an alert, the buttons go away |
| Set aside | you keep it again | back where it was, on the same step and due day |

Marks: none. No state breaks an invariant below.

## Flow  (agreed)
Sending cards. New cards are made before the due ones are read, so they go out in the same run. A card Telegram rejects is
logged and skipped; any other failed send is logged and ends the loop. Source: [flow-1.mmd](flow-1.mmd)

```
 ┌───────────────────────────┐ ┌──────────────────┐              ┌──────────────────────┐  ┌───────────────┐
 │  DailyJobs / OwnerRoutes  │ │  CardReview NEW  │              │  CardRepository NEW  │  │  TelegramApi  │
 └───────────────────────────┘ └──────────────────┘              └──────────────────────┘  └───────────────┘
               ┆                         ┆                                   ┆                     ┆
             ┌───────────────────────────────────────────────────────────────────┐                 ┆
             │[alt] once a day, after the digest                                 │                 ┆
             │ ┆ send(today)             ┆                                   ┆   │                 ┆
             │ ──────────────────────────►                                   ┆   │                 ┆
             │ ┆                         ┆ created_on(today)                 ┆   │                 ┆
             │ ┆                         ────────────────────────────────────►   │                 ┆
             │ ┆                         ┆ kept_without_card(free places)    ┆   │                 ┆
             │ ┆                         ────────────────────────────────────►   │                 ┆
             │ ┆                         ┆                                   ┆   │                 ┆
             │ ┆                       ┌───────────────────────────────────────┐ │                 ┆
             │ ┆                       │[loop] each concept                    │ │                 ┆
             │ ┆                       │ ┆ add(new card, due today)          ┆ │ │                 ┆
             │ ┆                       │ ────────────────────────────────────► │ │                 ┆
             │ ┆                       │ ┆                                   ┆ │ │                 ┆
             │ ┆                       └───────────────────────────────────────┘ │                 ┆
             │ ┆                         ┆                                   ┆   │                 ┆
             │┄[owner sends /review]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│                 ┆
             │ ┆ review(command)         ┆                                   ┆   │                 ┆
             │ ──────────────────────────►                                   ┆   │                 ┆
             │ ┆                         ┆                                   ┆   │                 ┆
             └───────────────────────────────────────────────────────────────────┘                 ┆
               ┆                         ┆ due(today)                        ┆                     ┆
               ┆                         ────────────────────────────────────►                     ┆
               ┆                         ┆                                   ┆                     ┆
               ┆                     ┌───────────────────────────────────────────────────────────────┐
               ┆                     │[loop] each due card                                           │
               ┆                     │   ┆ send_rich_message(card, 3 buttons)┆                     ┆ │
               ┆                     │   ──────────────────────────────────────────────────────────► │
               ┆                     │   ┆                                   ┆                     ┆ │
               ┆                     │ ┌────────────────────────────────────────┐                  ┆ │
               ┆                     │ │[opt] fails, and not a rejected message │                  ┆ │
               ┆                     │ │ ┆ log, stop the loop                ┆  │                  ┆ │
               ┆                     │ │ ┆────────────────────┐              ┆  │                  ┆ │
               ┆                     │ │ ◄────────────────────┘              ┆  │                  ┆ │
               ┆                     │ │ ┆                                   ┆  │                  ┆ │
               ┆                     │ └────────────────────────────────────────┘                  ┆ │
               ┆                     │   ┆                                   ┆                     ┆ │
               ┆                     └───────────────────────────────────────────────────────────────┘
               ┆                         ┆                                   ┆                     ┆
               ┆                       ┌─────────────────────────────────────────────────────────────┐
               ┆                       │[opt] /review and nothing due                                │
               ┆                       │ ┆ send_message(Nothing to review today.)                  ┆ │
               ┆                       │ ──────────────────────────────────────────────────────────► │
               ┆                       │ ┆                                   ┆                     ┆ │
               ┆                       └─────────────────────────────────────────────────────────────┘
               ┆                         ┆                                   ┆                     ┆
             ┌─────────────────────────────┐                                 ┆                     ┆
             │[opt] daily job              │                                 ┆                     ┆
             │ ┆ Done                    ┆ │                                 ┆                     ┆
             │ ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ │                                 ┆                     ┆
             │ ┆                         ┆ │                                 ┆                     ┆
             └─────────────────────────────┘                                 ┆                     ┆
               ┆                         ┆                                   ┆                     ┆
```

Grading a card. Source: [flow-2.mmd](flow-2.mmd). The database is written before Telegram is called, and the message is
rendered from what the database then holds.

```
 ┌───────────────┐    ┌──────────────────┐          ┌───────────────────────┐  ┌───────────────────────────────┐  ┌───────────────┐
 │  OwnerRoutes  │    │  CardReview NEW  │          │  learn_core schedule  │  │  Card + ReviewRepository NEW  │  │  TelegramApi  │
 └───────────────┘    └──────────────────┘          └───────────────────────┘  └───────────────────────────────┘  └───────────────┘
         ┆ grade(tap 7:good)    ┆                               ┆                              ┆                          ┆
         ───────────────────────►                               ┆                              ┆                          ┆
         ┆                      ┆ find(7)                       ┆                              ┆                          ┆
         ┆                      ───────────────────────────────────────────────────────────────►                          ┆
         ┆                      ┆                               ┆                              ┆                          ┆
         ┆                    ┌─────────────────────────────────────────────────────────────────────────────────────────────┐
         ┆                    │[opt] unknown card or unreadable data                                                        │
         ┆                    │ ┆ answer_callback_query(alert), stop                           ┆                          ┆ │
         ┆                    │ ──────────────────────────────────────────────────────────────────────────────────────────► │
         ┆                    │ ┆                               ┆                              ┆                          ┆ │
         ┆                    └─────────────────────────────────────────────────────────────────────────────────────────────┘
         ┆                      ┆ review(step, grade, today)    ┆                              ┆                          ┆
         ┆                      ────────────────────────────────►                              ┆                          ┆
         ┆                      ┆ record(review, placement)     ┆                              ┆                          ┆
         ┆                      ───────────────────────────────────────────────────────────────►                          ┆
         ┆                      ┆                               ┆                              ┆                          ┆
         ┆                    ┌─────────────────────────────────────────────────────────────────────────────────────────────┐
         ┆                    │[alt] card was due and kept                                                                  │
         ┆                    │ ┆ true, stored                  ┆                              ┆                          ┆ │
         ┆                    │ ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                          ┆ │
         ┆                    │ ┆ find(7), latest(7)            ┆                              ┆                          ┆ │
         ┆                    │ ───────────────────────────────────────────────────────────────►                          ┆ │
         ┆                    │ ┆ edit_rich_message(result, no buttons)                        ┆                          ┆ │
         ┆                    │ ──────────────────────────────────────────────────────────────────────────────────────────► │
         ┆                    │ ┆ answer_callback_query(no text)┆                              ┆                          ┆ │
         ┆                    │ ──────────────────────────────────────────────────────────────────────────────────────────► │
         ┆                    │ ┆                               ┆                              ┆                          ┆ │
         ┆                    │┄[not due or not kept]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│
         ┆                    │ ┆ false, nothing stored         ┆                              ┆                          ┆ │
         ┆                    │ ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                          ┆ │
         ┆                    │ ┆ answer_callback_query(alert)  ┆                              ┆                          ┆ │
         ┆                    │ ──────────────────────────────────────────────────────────────────────────────────────────► │
         ┆                    │ ┆ latest(7)                     ┆                              ┆                          ┆ │
         ┆                    │ ───────────────────────────────────────────────────────────────►                          ┆ │
         ┆                    │ ┆ edit_rich_message(as stored, no buttons)                     ┆                          ┆ │
         ┆                    │ ──────────────────────────────────────────────────────────────────────────────────────────► │
         ┆                    │ ┆                               ┆                              ┆                          ┆ │
         ┆                    └─────────────────────────────────────────────────────────────────────────────────────────────┘
         ┆                      ┆                               ┆                              ┆                          ┆
```

## Structure  (agreed)
Source: [structure.mmd](structure.mmd)

```
                                      ┌─────────────────────────────┐    ┌────────────────────┐
                                      │          DailyJobs          │    │    OwnerRoutes     │
                                      ├─────────────────────────────┤    ├────────────────────┤
                                      │ from vocab_digest           │    │ from vocab_digest  │
                                      ├─────────────────────────────┤    ├────────────────────┤
                                      │ every_day(cards, hour, job) │    │ on_command(review) │
                                      └─────────────────────────────┘    │ on_callback(card)  │
                                                     │                   └────────────────────┘
                                                     │                              │
                                                     └──────────┐   ┌───────────────┘
                                                                │   │
                                                                ▼   ▼
                                              ┌───────────────────────────────────────┐
                                              │              CardReview               │
                                              ├───────────────────────────────────────┤
                                              │ NEW telegram/learn/review.rs          │
                                              │ built from Learn by job, command, tap │
                                              ├───────────────────────────────────────┤
                                              │ send(today) JobOutcome                │
                                              │ review(OwnerCommand)                  │
                                              │ grade(OwnerTap)                       │
                                              └───────────────────────────────────────┘
                                                            │   │   │   │
                   ┌────────────────────────────────────────┘   │   │   └──────────────────────────────────────────────────┐
                   │                                     ┌──────┘   └─────────────────────────┐                            │
                   ▼                                     │                                    │                            │
  ┌────────────────────────────────┐                     ▼                                    ▼                            │
  │         CardRepository         │    ┌────────────────────────────────┐    ┌───────────────────────────────┐            │
  ├────────────────────────────────┤    │        ReviewRepository        │    │           LearnCore           │            ▼
  │ NEW learn/graph                │    ├────────────────────────────────┤    ├───────────────────────────────┤    ┌──────────────┐
  ├────────────────────────────────┤    │ NEW learn/graph                │    │ CHANGED learn/core            │    │ TelegramApi  │
  │ created_on(day)                │    ├────────────────────────────────┤    ├───────────────────────────────┤    ├──────────────┤
  │ kept_without_card(kind, limit) │    │ record(Review, Placement) bool │    │ place_new_card(today) CHANGED │    │ unchanged    │
  │ add(NewCard)                   │    │ latest(card)                   │    │ render_reviewed_card() NEW    │    └──────────────┘
  │ due(today)                     │    └────────────────────────────────┘    │ render_card(Card)             │
  │ find(id)                       │                                          └───────────────────────────────┘
  └────────────────────────────────┘
```

- `CardRepository` and `ReviewRepository` are traits with a `Sqlite...` implementation over `Rc<Connection>`, like the repositories beside them. They use `Step`, `Grade` and `Placement` from `learn-core`.
- `kept_without_card(kind, limit)` returns `Concept`s in `concept_rank` order: priority highest first, then slug.
- `due(today)` returns cards of `kept` concepts with `due_day <= today`, oldest due day first, then card id.
- `record(review, placement)` inserts the review and moves the card in one transaction, only if the card is still due on the review's UTC day and its concept is kept. It returns whether it did. The daily limit comes from `schedule::new_cards_allowed(created_on(today))`.
- `place_new_card(today)` in `learn-core` gives step 0, due `today` instead of tomorrow. The rest of the schedule is unchanged.
- A button's callback data is `learn:card:<card id>:<again|good|easy>`.
- `render_reviewed_card(card, grade, next_day)` is `render_card` plus the line `<p>Good · next review 2026-12-31</p>`. `render_card` and `html::Card` stay as they are.
- One function in `review.rs` turns a stored card, its latest review and today into the message and keyboard, and serves sending and editing alike. After a tap the keyboard is left out, which removes the buttons.

## Files  (agreed)
Now. Source: [files-now.mmd](files-now.mmd)

```
learn/
├── core/
│   ├── src/html.rs                             render_card
│   ├── src/schedule.rs                         place_new_card
│   └── tests/
└── graph/
    ├── Cargo.toml
    ├── src/concepts.rs
    ├── src/edges.rs
    ├── src/sightings.rs
    ├── src/lib.rs
    └── tests/
telegram/
├── src/main.rs
├── src/learn/mod.rs                            already has pub mod review
├── src/learn/review.rs                         empty
└── tests/specs/learn/
e2e/smoke/src/
├── main/kotlin/split/e2e/smoke/BotDatabase.kt
└── smoke/kotlin/split/e2e/smoke/
```

After. Source: [files-after.mmd](files-after.mmd)

```
learn/                                                   part 1, merged
├── core/
│   ├── src/html.rs                                      CHANGED adds render_reviewed_card
│   ├── src/schedule.rs                                  CHANGED a new card is due the same day
│   ├── tests/html.rs                                    CHANGED
│   └── tests/schedule.rs                                CHANGED
└── graph/
    ├── Cargo.toml                                       CHANGED learn-core becomes a normal dependency
    ├── src/cards.rs                                     NEW CardRepository
    ├── src/reviews.rs                                   NEW ReviewRepository
    ├── src/lib.rs                                       CHANGED exports both
    ├── tests/cards.rs                                   NEW
    └── tests/reviews.rs                                 NEW
telegram/                                                part 2
├── src/learn/review.rs                                  CHANGED was empty, holds CardReview
├── src/learn/mod.rs                                     CHANGED holds the shared text cut
├── src/learn/digest.rs                                  CHANGED uses it
├── src/main.rs                                          CHANGED three wiring lines
├── tests/specs/learn/mod.rs                             CHANGED one line
├── tests/specs/learn/card_review.rs                     NEW
└── tests/specs/support/fake_api.rs                      CHANGED can reject a card
deploy/README.md                                         CHANGED daily cards and /review
e2e/smoke/src/                                           part 2
├── main/kotlin/split/e2e/smoke/BotDatabase.kt           CHANGED givenDueCard
├── test/kotlin/split/e2e/smoke/BotDatabaseSpec.kt       CHANGED
└── smoke/kotlin/split/e2e/smoke/CardReviewSmokeSpec.kt  NEW
```

### Build order
- **Part 1**, now, in parallel with `vocab_digest`: `learn/graph` (the card and review repositories and their tests) and `learn/core` (`place_new_card`, `render_reviewed_card` and their tests). Nothing under `telegram/`, `e2e/` or `storage/`, and not the Dockerfile.
- **Part 2**, after `vocab_digest` is merged into `main` and this branch is updated: `telegram/src/learn/review.rs`, the wiring, the chat specs and the smoke spec.

## Rules  (agreed)
Making a card, in the daily job:

| ID | concept is kept | already has a recognition card | among the best ranked that fit today's free places | result |
|----|------|------|------|--------|
| R1 | yes | no | yes | a card on step 0, due today, sent in the same run |
| R2 | yes | no | no | no card today |
| R3 | yes | yes | any | no second card |
| R4 | no | any | any | no card |

The card's front is `What is “<term>”?`. Its back is the definition, then the example on a new line; a blank example is left out. Both are stored in full when the card is made.

When a card is rendered, sent or redrawn, the definition and the example are each cut to 1,000 characters, by the helper the digest uses: 1,000 characters stay as they are, 1,001 become 999 and `…`. A stored back is split at its first line break to tell the two apart, so a card's answer never shows more than 2,001 characters, whatever is stored.

Sending:

| ID | concept is kept | due day | asked by | result |
|----|------|------|------|--------|
| R5 | yes | today or earlier | daily job or `/review` | one message per card, oldest due first, with Again / Good / Easy |
| R6 | yes | later | either | not sent |
| R7 | no | any | either | not sent |
| R8 | no card qualifies | | daily job | no message; the job is `Done` |
| R9 | no card qualifies | | `/review` | `Nothing to review today.` |

Tapping a grade:

| ID | card exists and the data is readable | concept is kept | card is due | result |
|----|------|------|------|--------|
| R10 | yes | yes | yes | review stored, card moved by `schedule::review`, message shows the grade and next day, no buttons |
| R11 | yes | yes | no | nothing stored; alert `Already reviewed. Next review 2026-12-31.`; the message shows the last grade, no buttons |
| R12 | yes | no | any | nothing stored; alert `You no longer keep this concept.`; the message loses its buttons and shows the last grade if there is one |
| R13 | no | | | nothing stored; alert `This card no longer exists.`; the message is left alone |

Failures:

| ID | what fails | result |
|----|------|--------|
| R14a | sending a card: Telegram rejects the message itself (`Refusal::is_about_the_message`) | logged; the job goes on with the next card and is `Done` |
| R14b | sending a card: anything else (Telegram unreachable, a timeout, a rate limit, chat not found) | logged; the job stops at once, does not try the remaining cards, and is still `Done`, so nothing is tried again that day and the job sends nothing twice |
| R14c | either of these in `/review` | the same: a rejected card is skipped, anything else stops the rest |
| R15 | editing the message after the grade is stored | the grade stays; the old buttons are still there, and the next tap on them falls under R11, which repairs the message |
| R16 | storing the grade | neither the review nor the card changes; the message keeps its buttons, so the tap can be repeated |
| R17 | the database in the daily job, before anything is sent | the job returns the error and sends nothing; the next call, 10 minutes later, fills the day up to 5 cards, not beyond, and sends |

In all three R14 rows the cards that did not go out stay due, for `/review` or the next morning.

Examples, with today = 2026-12-28:
- X1 (new card): kept on 12-28 at 06:00, before the job at 07:00: made, due and sent on 12-28 at 07:00. Kept at 09:00: made, due and sent on 12-29 at 07:00.
- X2 (daily limit): 7 kept concepts and 0 / 4 / 5 cards already made today give 5 / 1 / 0 new cards.
- X3 (due day): cards due 12-27 / 12-28 / 12-29 are sent / sent / not sent.
- X4 (grades): from step 0, Again gives step 0 due 2026-12-29, Good gives step 1 due 2026-12-31, Easy gives step 2 due 2027-01-04.
- X5 (last step): Easy on step 3 and Good on step 4 both give step 4, due 2027-02-01.
- X6 (late review): a step 1 card due 12-20 and graded Good on 12-28 is due 2027-01-04, counted from the review.
- X7 (familiarity): a concept's only card on step 0 / 1 / 2 / 4 reads 0 / 0.25 / 0.5 / 1; Again on step 4 brings it back to 0.
- X8 (day boundary): for a card due 12-29, a tap at 2026-12-28T23:59:59Z is refused and a tap at 2026-12-29T00:00:00Z counts.

## Invariants  (agreed)
- I1: Each time a card comes due, at most one review is stored, however many copies of its message exist and however often they are tapped.
- I2: At most 5 cards are made per UTC day, however often the job runs.
- I3: A concept has at most one recognition card.
- I4: A stored review and the card's move happen together or not at all.
- I5: After a tap on a known card, that message has no buttons, unless storing the grade or editing the message failed.
- I6: The answer never appears outside the spoiler, before or after grading.

Checked against each state: I1 holds in "Card in chat with buttons" even with several copies, because every grade moves the due day to tomorrow or later and `record` stores nothing for a card that is not due. No message ids need to be stored.

## Enforcement map  (agreed)
Places: **graph** = `learn/graph/tests/{cards,reviews}.rs`, **core** = `learn/core/tests/{html,schedule}.rs`, **chat** = `telegram/tests/specs/learn/card_review.rs` asserting on `w.chat()`, **smoke** = `CardReviewSmokeSpec`. Tests set the clock or pass the day; none reads the real date.

| ID | item | part | mechanism | test name |
|----|------|------|-----------|-----------|
| R1, X1 | due the same day | 1 | core | `a new card is due on the day it is made` |
| R1, X1, create | new card | 2 | chat, kept before and after the job of the day | `a kept concept arrives as a card with the next daily job` |
| R1 | card text | 2 | chat, one case with and one without an example | `the answer is the definition and the example when there is one` |
| R2 | best ranked first | 1 | graph | `the best ranked kept concepts without a card come first` |
| R2, X2 | daily limit | 2 | chat, one case per count | `only the best ranked concepts get the free places of the day` |
| R3, I3 | one card per concept | 1 | graph | `a concept that has a card gets no second one` |
| R4 | not kept | 1 | graph, one case per status | `only kept concepts become cards` |
| R5, R6, X3 | due or not | 1 | graph, one case per day | `cards due today or earlier are due, oldest first` |
| R5, daily | due cards are sent | 2 | chat | `the daily job sends every due card` |
| R7 | set aside | 1 | graph, one case per status | `cards of concepts that are not kept are not due` |
| R8, E6, quiet | silent job | 2 | chat, and the outcome is `Done` | `the daily job says nothing when no card is due` |
| R5, review | on demand | 2 | chat | `review sends the due cards` |
| R9, empty | nothing due | 2 | chat | `review says when there is nothing to do` |
| states table | `/review` makes no cards | 2 | chat | `review never makes new cards` |
| R10, X4, X5, grade | grading | 2 | chat, one case per step and grade | `a grade moves the card and shows the next day in place` |
| X6 | late review | 2 | chat | `a late review counts from the day it happened` |
| R11, stale | old copy | 2 | chat | `grading a second copy is refused and brings it up to date` |
| R12 | set aside, tapped | 2 | chat, one case with and one without an earlier review | `a card of a concept you stopped keeping can not be graded` |
| states table | set aside, kept again | 2 | chat | `a concept kept again continues where its card was` |
| R13 | unknown card | 2 | chat, cases: missing id, unknown grade, no grade | `a tap on a card that does not exist says so` |
| X8 | day boundary | 1 | graph, `record` at each instant | `a card can be graded from midnight UTC of its due day` |
| R14a, R14c, E6 | rejected card | 2 | chat, the fake rejects the first of three cards; once through the job, where the outcome is `Done`, once through `/review` | `a card telegram rejects does not hold back the others` |
| R14b, E6 | Telegram fails | 2 | chat, three due cards and the second send fails, one case each for unreachable, a lost answer and a 429: one attempt after the first card and no more, the day is recorded, no further attempt 10 minutes later, and `/review` brings the unsent cards | `the cards job stops for the day when telegram can not be reached` |
| R14b, R14c | Telegram fails during `/review` | 2 | chat, the first of three sends fails: no further attempt | `review stops when telegram can not be reached` |
| R1, long text | cut texts | 2 | chat, 1,000 and 1,001 characters for the definition and for the example, in a sent and in a graded card; the stored back is unchanged | `a long answer is cut when the card is shown` |
| R15, flow 2 | failed edit | 2 | chat, the fake fails one edit; the grade is stored, the next tap falls under R11 | `a grade survives a failed edit and the next tap repairs the message` |
| R16, I4 | store fails | 1 | graph, a trigger in the test database rejects the card update | `a review that can not move its card is not stored` |
| R17, E6 | database fails | 2 | chat, a trigger in the test database rejects new cards, then is dropped | `a daily job that fails in the database sends nothing and can run again` |
| I2 | daily limit, repeated job | 2 | chat, `send` called three times on one day with concepts kept in between | `running the job again never makes more than five cards a day` |
| I1 | one review per due date | 1 | graph, every sequence of 3 grades from every step on one day, 5 × 27 cases | `a due card takes one grade however often it is tapped` |
| I5 | no buttons after a tap | 2 | chat, asserted in the R10, R11 and R12 cases | same tests |
| I6 | hidden answer | 1 | core, `render_card` and `render_reviewed_card` for each grade | `the answer is only ever inside the spoiler` |
| X7, rank | familiarity | 1 | graph, through `record` and `ranked()` | `a concept becomes familiar as its card is graded` |
| flow 1 | make, then read, then send | 2 | chat: a new card arrives in the run that makes it | `a kept concept arrives as a card with the next daily job` |
| E1, E3, E4, E5, E7, E9, E10 | wiring in `main.rs` and the image | 2 | smoke: the card arrives from the daily job, Good, then `/review` | `the owner reviews the card of the day` |
| E2 | guard | - | `vocab_digest`'s own tests of `OwnerRoutes` | none here |
| E8 | statuses | 2 | chat, the R12 and "kept again" tests change the status through `set_status` | same tests |
| spoiler | covered on a phone | 2 | by eye: only a Telegram client draws spoilers | none |

- I1 is an exhaustive loop, not a property-based test: the space is small, and the workspace has no property-test library.
- `FakeTelegramApi::refuse_concept` recognises only a digest message today; it learns to recognise a card as well.
- `World` itself is not changed. `card_review.rs` adds the three registrations to `w.owner_routes()` and `w.daily_jobs()` and starts that bot with `w.run_bot(...)`, so the chat specs go through the real polling loop and routes, and the digest specs keep their transcripts.
- The smoke spec may not query the database (`SourceRulesSpec`), so `BotDatabase` gets one setup method, `givenDueCard(term, definition)`, which inserts a kept concept and a card due today, with a unit test in `BotDatabaseSpec`.
- Existing tests that change on purpose: `a_new_card_starts_on_the_first_step` in `learn/core/tests/schedule.rs` now asserts a due day of tomorrow; it becomes today.
- Part 1 finishes with `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`. Part 2 adds `./gradlew check` and `./gradlew :e2e:smoke:test`, the last one only while no other worktree runs it.

## Open questions
None open. Decided by the lead agent's review:
- [x] Q1. resolved: `vocab_digest` merges first, then this track adds its own lines to `main.rs`. See [Build order](#build-order).
- [x] Q2. resolved: `learn/core` may change, and `learn-core` becomes a normal dependency of `learn-graph`.
- [x] Q3. resolved: this track adapts to `vocab_digest`'s interface; E1 to E10 describe it.
- [x] Q4. resolved, changed from the first draft: a new card is due on the day it is made, and the job makes cards before it sends them. The job usually runs before the owner taps Keep, so "due tomorrow" would have shown a kept concept two days later.
- [x] Q5. resolved: the question is `What is “lock file”?`.
- [x] Q6. resolved: the answer includes the example, under the definition.
- [x] Q7. resolved: no limit on how many due cards arrive at once.
- [x] Q8. resolved: unanswered cards are sent again by each daily job and each `/review`.
- [x] Q9. resolved: cards of a concept that is no longer kept are set aside, and continue if it is kept again.
- [x] Q10. resolved: a mistaken tap can not be undone.
- [x] Q11. resolved: `/review` is not in the bot's command menu.
- [x] Q12. resolved: days are UTC.
- [x] Q13. resolved after the first review of part 2: when Telegram can not be reached, the cards job stops for the day instead of trying every card (30 s each) or retrying later (duplicates). See R14.
- [x] Q14. resolved: definition and example are cut to 1,000 characters each when a card is rendered, with the digest's helper.
- [x] Q15. resolved: `deploy/README.md` covers the daily cards and `/review`.
