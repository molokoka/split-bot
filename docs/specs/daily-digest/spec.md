# Daily vocabulary digest
Status: ready for build
Size: medium, because it is a few behaviours in one area with no new technology. It does add one small migration (Q1).

Linear: PST-36. Plan: [docs/vocabulary-bot-plan.md](../../vocabulary-bot-plan.md), wave 2, track E.

## Intent  (agreed)
As the bot's single owner, I want a few messages a day, one per concept I recently asked about, each with buttons to say what to do with it, so that I decide what is worth learning in under a minute.

What it looks like in the chat, after tapping Keep on the first concept:

```
lock file — kept
Records the exact version of every installed package.
package-lock.json in mobile/ pins zod to one version.
[✓ Keep] [Skip] [Know it]

npm ci
Installs exactly what the lock file says.
npm ci runs before the mobile tests.
[Keep] [Skip] [Know it]
```

### What is already built
One message per concept, five a day, is built, tested and uncommitted in this worktree, with everything else described here. This build adds only the handling of a rejected concept (R31 to R34):
- `telegram/src/api.rs` and `telegram/src/http_api.rs`: an error that carries Telegram's code and reason;
- `telegram/src/learn/digest.rs`: skip a rejected concept, stop on anything else;
- `FakeTelegramApi`: a send can be rejected with a code and a reason;
- the `daily_run` line of `docs/vocabulary-bot-plan.md`, and their tests.

Everything else must keep passing unchanged. `NEW` and `CHANGED` in the drawings compare with `main`.

## Out of scope  (agreed)
- Creating cards, `/review`, grading (track F, PST-37). This track only stores `kept`. It builds and merges first; track F builds its storage part in parallel and its Telegram part on top of this one.
- The nightly job, `learn-import` in the Docker image, failure alerts (track G, PST-38).
- `/map` and a term's neighbours (track H, PST-39).
- Showing `/rank` in Telegram's command menu: `set_my_commands` shows one menu to every account.
- Changing any split command, or its texts. A refused split message is logged with Telegram's reason too, because both use the same send, but the bot handles it as before.
- Noticing a refused *edit* or *answer*: `HttpTelegramApi` keeps ignoring those replies, because Telegram also refuses edits that change nothing.
- Sending the messages silently: each one notifies like any other message.
- Per-user time zones. Days and the digest hour are UTC, like every day in the plan.

## Feature map  (agreed)
Source: [features.mmd](features.mmd)

```
                                                                                       ╭─ tap Keep: keep
                            ╭─ wait for the day's concepts, one message each: digest ──├─ tap Skip: skip
                            │                                                          ├─ tap Know it: know
private chat with the bot ──┤                                                          ╰─ tap another button on the same message: change
                            ├─ type /rank: rank
                            ├─ type /start or /help or anything else: split
                            ╰─ same things from another account: stranger
```

A leaf ends with its ID. The existing entry points of the private chat are `/start`, `/help` and the "I only work inside group chats" reply to anything else; they stay as they are.

How to check it. Rust checks run with `cargo test -p split-telegram --test specs learn`; the smoke check is `./gradlew :e2e:smoke:test`.
- **digest.** Import candidates, move the clock past the digest hour, run one poll. The chat shows one rich message per concept, highest priority first, five at most, each with its definition and example visible. A second poll, and a restarted bot on the same database, add nothing.
- **keep, skip, know.** Tap the button. The heading of the same message shows `— kept`, `— skipped` or `— known`, the button gets a ✓, the other messages do not change, and `/rank` (a second view, read from the database) reflects it: `known` shows 100%, `skipped` leaves the table.
- **change.** Tap another button on the same message. The message shows only the new decision.
- **rank.** Type `/rank` in the private chat. A table comes back, highest priority first.
- **stranger.** Another account types `/rank`, or sends digest callback data. The chat shows exactly what it shows today for an unknown command or a dead button, and every concept's status is unchanged.
- **split.** All existing specs pass unchanged, and the smoke suite passes with the owner set to Alice, who also uses the split commands.

Gotchas:
- The edited message does not prove the status was stored: read it back through `/rank` or `ConceptRepository::find`.
- `HttpTelegramApi::edit_rich_message` ignores an error reply from Telegram, so `Ok(())` does not prove the edit was shown.
- The Rust `FakeTelegramApi` puts every chat in one transcript. A test about *where* a message went must check the chat id in `sent_rich_messages`.
- `Keep` is on every concept's message, so a test must always say which message it taps (`onMessage`, or the message id in `owner_taps`).
- The smoke bot long-polls for up to 30 s, so the messages are not instant. After adding concepts, send any text in a **group** chat: that ends the poll, the daily jobs run in the same round, and the private chat's transcript stays clean. `TelegramChat.say` returns only after that round.
- The smoke suite resets every table between tests, including the new ones, so what was sent today is forgotten too. Without concepts nothing is sent, so other specs are not disturbed.
- All worktrees share the Compose project `split-e2e-compose`. Run the smoke suite only when no other track is running it. Check that Docker is running first.

## States  (agreed)
### The day's messages
Source: [states-1.mmd](states-1.mmd)

```
                                                                    ╭───────────────────────╮                  ╭─────────────────╮
╭──◯──╮             ╭────────────────────╮     Telegram fails       │  Some missing BREAKS  ├─rest tried later►│  Today is done  │          ╭──◯──╮
│  ●  ├─new UTC day►│  Nothing sent yet  ├─────────────┬───────────►│           1           │         ╭───────►│                 ├─day ends►│  ◉  │
╰──◯──╯             ╰────────────────────╯             │            ╰───────────────────────╯         │        ╰─────────────────╯          ╰──◯──╯
                                                       │                                              │
                                                       ╰───────────hour passed [candidates]───────────╯
```

"Nothing sent yet" also covers a day without candidates: the bot sends nothing and looks again every round, so a late import still gets its messages that day. "Today is done" means every concept of the list was confirmed or rejected. "Some missing" is entered when Telegram fails in a way that is not about one concept, and left when the rest was tried without such a failure; each try is at least 10 minutes after the last failure and sends only what is not confirmed. If the day ends in "Nothing sent yet" or "Some missing", nothing is lost: the concepts not confirmed are eligible again tomorrow.

### One concept
Source: [states-2.mmd](states-2.mmd)

```
╭──◯──╮          ╭────────────────────────────╮           ╭────────────────────╮              ╭────────────────────╮            ╭──◯──╮
│  ●  ├─imported►│     Not shown BREAKS 3     ├─confirmed►│  Shown, undecided  ├─tap a button►│  Decided BREAKS 2  ├─left as is►│  ◉  │
╰──◯──╯          ╰┬───────────────────────────╯           ╰────────────────────╯              ╰──┬─────────────────╯            ╰──◯──╯
                  │                          ▲                                                   │             ▲
                  ╰─rejected, tomorrow again─╯                                                   ╰─tap another─╯
```

"Decided" is kept, skipped or known. Messages of past days stay tappable, and an undecided concept is not sent again.

Marks:
1. `BREAKS` I1: Nothing sent yet -> a send reaches Telegram but its answer is lost (timeout, or power cut before the bot marks it) -> Some missing -> a second copy of that one concept arrives. Accepted (Q5). Both copies point at the same stored row, so both work; the copy you did not tap keeps its old look until you tap it. The concepts confirmed before it are not repeated.
2. `BREAKS` I3: Shown -> you tap Keep -> the status is stored but Telegram refuses the edit -> the message still looks undecided. Accepted (Q6). The next tap on that message redraws it from the database.
3. `BREAKS` I6: five concepts with the highest priority are each rejected every day -> Not shown, again and again -> they take all five places, and nothing below them is ever sent. Accepted: it needs five such concepts at once, no text that causes even one is known, and every rejection is logged with its reason. One to four of them only cost places.

## Flow  (agreed)
### Sending the day's concepts
Source: [flow-1.mmd](flow-1.mmd)

```
 ┌────────────┐                    ┌─────────────┐                     ┌───────────┐                            ┌───────────────┐ ┌────────────┐
 │  PollLoop  │                    │  DailyJobs  │                     │  Digests  │                            │  learn-graph  │ │  Telegram  │
 └────────────┘                    └─────────────┘                     └───────────┘                            └───────────────┘ └────────────┘
        ┆ run_due(), after the updates    ┆                                  ┆                                          ┆                ┆
        ──────────────────────────────────►                                  ┆                                          ┆                ┆
        ┆                                 ┆ digest done today?               ┆                                          ┆                ┆
        ┆                                 ──────────────────────────────────────────────────────────────────────────────►                ┆
        ┆                                 ┆                                  ┆                                          ┆                ┆
        ┆                         ┌────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
        ┆                         │[opt] hour passed and not done                                                                              │
        ┆                         │       ┆ run(today)                       ┆                                          ┆                ┆     │
        ┆                         │       ───────────────────────────────────►                                          ┆                ┆     │
        ┆                         │       ┆                                  ┆ today's list, or pick and store top 5    ┆                ┆     │
        ┆                         │       ┆                                  ───────────────────────────────────────────►                ┆     │
        ┆                         │       ┆                                  ┆                                          ┆                ┆     │
        ┆                         │ ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
        ┆                         │ │[alt] no candidates                                                                                     │ │
        ┆                         │ │     ┆ NothingYet                       ┆                                          ┆                ┆   │ │
        ┆                         │ │     ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                                          ┆                ┆   │ │
        ┆                         │ │     ┆                                  ┆                                          ┆                ┆   │ │
        ┆                         │ │┄[a list]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│ │
        ┆                         │ │     ┆                                  ┆                                          ┆                ┆   │ │
        ┆                         │ │ ┌────────────────────────────────────────────────────────────────────────────────────────────────────┐ │ │
        ┆                         │ │ │[loop] each concept not confirmed, in order                                                         │ │ │
        ┆                         │ │ │   ┆                                  ┆ sendRichMessage + keyboard               ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                  ────────────────────────────────────────────────────────────► │ │ │
        ┆                         │ │ │   ┆                                  ┆                                          ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                ┌──────────────────────────────────────────────┐              ┆ │ │ │
        ┆                         │ │ │   ┆                                │[opt] Telegram accepts                        │              ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ┆ mark this concept confirmed              ┆ │              ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ───────────────────────────────────────────► │              ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ┆                                          ┆ │              ┆ │ │ │
        ┆                         │ │ │   ┆                                └──────────────────────────────────────────────┘              ┆ │ │ │
        ┆                         │ │ │   ┆                                  ┆                                          ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                ┌────────────────────────────────────┐       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                │[opt] Telegram rejects this message │       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ┆ log the reason, go on            │       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ┆───────────────────────┐          │       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ◄───────────────────────┘          │       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                │ ┆                                  │       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                └────────────────────────────────────┘       ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                  ┆                                          ┆                ┆ │ │ │
        ┆                         │ │ │ ┌──────────────────────────────────────┐                                        ┆                ┆ │ │ │
        ┆                         │ │ │ │[opt] Telegram fails otherwise        │                                        ┆                ┆ │ │ │
        ┆                         │ │ │ │ ┆ error, stop here, wait 10 min    ┆ │                                        ┆                ┆ │ │ │
        ┆                         │ │ │ │ ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ │                                        ┆                ┆ │ │ │
        ┆                         │ │ │ │ ┆                                  ┆ │                                        ┆                ┆ │ │ │
        ┆                         │ │ │ └──────────────────────────────────────┘                                        ┆                ┆ │ │ │
        ┆                         │ │ │   ┆                                  ┆                                          ┆                ┆ │ │ │
        ┆                         │ │ └────────────────────────────────────────────────────────────────────────────────────────────────────┘ │ │
        ┆                         │ │     ┆ Done, all tried                  ┆                                          ┆                ┆   │ │
        ┆                         │ │     ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                                          ┆                ┆   │ │
        ┆                         │ │     ┆ record done today                ┆                                          ┆                ┆   │ │
        ┆                         │ │     ──────────────────────────────────────────────────────────────────────────────►                ┆   │ │
        ┆                         │ │     ┆                                  ┆                                          ┆                ┆   │ │
        ┆                         │ └────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
        ┆                         │       ┆                                  ┆                                          ┆                ┆     │
        ┆                         └────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
        ┆                                 ┆                                  ┆                                          ┆                ┆
```

Read it top down: every polling round ends with `run_due()`. A rejected concept is skipped and stays unconfirmed. If every concept of a stored list is confirmed already (the bot died just before recording the day), the job sends nothing and returns `Done`. Jobs run while the loop is in its `Handling` phase, so a stop signal waits for them, and they are skipped once a stop was requested during the updates.

### A tap or `/rank`
Source: [flow-2.mmd](flow-2.mmd)

```
 ┌────────────┐         ┌─────────────────┐          ┌───────────────┐              ┌───────────┐               ┌───────────────┐
 │  Telegram  │         │  CommandRouter  │          │  OwnerRoutes  │              │  Digests  │               │  learn-graph  │
 └────────────┘         └─────────────────┘          └───────────────┘              └───────────┘               └───────────────┘
        ┆ tap or command         ┆                           ┆                            ┆                             ┆
        ─────────────────────────►                           ┆                            ┆                             ┆
        ┆                        ┆ handle(update)            ┆                            ┆                             ┆
        ┆                        ────────────────────────────►                            ┆                             ┆
        ┆                        ┆                           ┆                            ┆                             ┆
    ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
    │[alt] not the owner's private chat, or not a learn route                                                               │
    │   ┆                        ┆ false                     ┆                            ┆                             ┆   │
    │   ┆                        ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄                            ┆                             ┆   │
    │   ┆                        ┆ existing split routes     ┆                            ┆                             ┆   │
    │   ┆                        ┆───────────────────────┐   ┆                            ┆                             ┆   │
    │   ┆                        ◄───────────────────────┘   ┆                            ┆                             ┆   │
    │   ┆                        ┆                           ┆                            ┆                             ┆   │
    │┄[/rank]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│
    │   ┆                        ┆                           ┆ ranked()                   ┆                             ┆   │
    │   ┆                        ┆                           ───────────────────────────────────────────────────────────►   │
    │   ┆ sendRichMessage (table)┆                           ┆                            ┆                             ┆   │
    │   ◄─────────────────────────────────────────────────────                            ┆                             ┆   │
    │   ┆                        ┆                           ┆                            ┆                             ┆   │
    │┄[learn tap, unknown prefix]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│
    │   ┆ alert "This message is no longer available."       ┆                            ┆                             ┆   │
    │   ◄─────────────────────────────────────────────────────                            ┆                             ┆   │
    │   ┆                        ┆                           ┆                            ┆                             ┆   │
    │┄[digest tap]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│
    │   ┆                        ┆                           ┆ day, position, decision    ┆                             ┆   │
    │   ┆                        ┆                           ─────────────────────────────►                             ┆   │
    │   ┆                        ┆                           ┆                            ┆ concept at day, position    ┆   │
    │   ┆                        ┆                           ┆                            ──────────────────────────────►   │
    │   ┆                        ┆                           ┆                            ┆                             ┆   │
    │ ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
    │ │[alt] not stored                                                                                                   │ │
    │ │ ┆ alert "This digest is no longer available."        ┆                            ┆                             ┆ │ │
    │ │ ◄──────────────────────────────────────────────────────────────────────────────────                             ┆ │ │
    │ │ ┆                        ┆                           ┆                            ┆                             ┆ │ │
    │ │┄[stored]┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│ │
    │ │ ┆                        ┆                           ┆                            ┆ set_status                  ┆ │ │
    │ │ ┆                        ┆                           ┆                            ──────────────────────────────► │ │
    │ │ ┆                        ┆                           ┆                            ┆ read the concept again      ┆ │ │
    │ │ ┆                        ┆                           ┆                            ──────────────────────────────► │ │
    │ │ ┆ editMessageText + keyboard                         ┆                            ┆                             ┆ │ │
    │ │ ◄──────────────────────────────────────────────────────────────────────────────────                             ┆ │ │
    │ │ ┆ answerCallbackQuery    ┆                           ┆                            ┆                             ┆ │ │
    │ │ ◄──────────────────────────────────────────────────────────────────────────────────                             ┆ │ │
    │ │ ┆                        ┆                           ┆                            ┆                             ┆ │ │
    │ └───────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
    │   ┆                        ┆                           ┆                            ┆                             ┆   │
    └───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
        ┆                        ┆                           ┆                            ┆                             ┆
```

`OwnerRoutes` runs before anything else in `CommandRouter::handle_update`. This matters: the existing callback path registers the chat as a split *group*, which must not happen for the owner's private chat.

## Structure  (agreed)
Source: [structure.mmd](structure.mmd)

```
                      ┌───────────────────────┐
                      │   PollLoop CHANGED    │
                      ├───────────────────────┤
                      │ with_daily_jobs(jobs) │
                      └───────────────────────┘
                                │   │
                  ┌─────────────┘   └──────────────┐
                  │                                │
                  ▼                                ▼
   ┌────────────────────────────┐    ┌───────────────────────────┐
   │    DailyJobs NEW shared    │    │   CommandRouter CHANGED   │
   ├────────────────────────────┤    ├───────────────────────────┤
   │ every_day(name, hour, job) │    │ with_owner_routes(routes) │
   │ run_due()                  │    └───────────────────────────┘
   └────────────────────────────┘                  │
                │   │                              │
  ┌─────────────┘ ┌─┘                              │
  │               │                                │
  │               │                                ▼
  │               │                ┌──────────────────────────────┐
  │               ▼                │    OwnerRoutes NEW shared    │
  │  ┌────────────────────────┐    ├──────────────────────────────┤
  │  │ DailyRunRepository NEW │    │ on_command(name, handler)    │
  │  └────────────────────────┘    │ on_callback(prefix, handler) │
  │                                │ handle(update) bool          │
  │                                └──────────────────────────────┘
  │                                              │   │
  └──────────────────┐   ┌───────────────────────┘   │
                     │   │                  ┌────────┘
                     ▼   ▼                  ▼
               ┌──────────────┐    ┌─────────────────┐
               │ Digests NEW  │    │ RankCommand NEW │
               ├──────────────┤    ├─────────────────┤
               │ send(today)  │    │ handle(command) │
               │ tap(tap)     │    └─────────────────┘
               └──────────────┘
                       │
                       └──────────┐
                                  │
                                  ▼
                      ┌──────────────────────┐
                      │ DigestRepository NEW │
                      └──────────────────────┘
```

Repositories are reached through traits in `learn-graph`, in the style of `ConceptRepository`, which `Digests` and `RankCommand` also use (left out of the drawing).

### What track F gets
Names may change in the build; the shape may not.

```rust
// telegram/src/learn/mod.rs
pub type Clock = Rc<dyn Fn() -> OffsetDateTime>;
#[derive(Clone)]
pub struct Learn { pub db: Rc<Connection>, pub telegram_api: Rc<dyn TelegramApi>, pub clock: Clock, pub owner_id: i64 }

// telegram/src/learn/daily.rs
pub enum JobOutcome { Done, NothingYet }        // a job is Fn(Date) -> BotResult<JobOutcome>

// telegram/src/learn/owner.rs
pub struct OwnerCommand { pub chat_id: i64, pub args: String }
pub struct OwnerTap { pub chat_id: i64, pub message_id: i64, pub callback_query_id: String, pub data: String }
```

`main.rs` ends up with two chains. Track F adds the three marked lines and nothing else; each line builds what it needs from `learn`, because all state is in SQLite:

```rust
OwnerRoutes::new(&learn)
    .on_command("rank", rank::command(&learn))
    .on_callback("digest", digest::tap(&learn))
    .on_command("review", review::command(&learn))              // track F
    .on_callback("card", review::tap(&learn))                   // track F

DailyJobs::new(&learn)
    .every_day("digest", daily_hour, digest::job(&learn))
    .every_day("cards", daily_hour, review::job(&learn))        // track F
```

**Routes.** `OwnerRoutes` takes any number of commands and callback prefixes. Callback data is `learn:<prefix>:<rest>`, and `OwnerTap::data` is `<rest>`:
- the digest uses `learn:digest:2026-12-28:3:keep`: the day, the concept's position in that day's list (from 1), and `keep`, `skip` or `know`. That is about 32 of Telegram's 64 bytes. A slug could be longer than the limit, so it is not used;
- track F uses `learn:card:<card id>:<grade>`.

**The daily trigger.** What a job returns decides its next call:

| Job returns | recorded for today | next call |
|----|----|----|
| `Done` | yes | tomorrow, at its hour |
| `NothingYet` | no | the next polling round, at most about 30 s later |
| an error, or a panic | no | the first round at least 10 minutes later; at once after a restart, because the wait is kept in memory |

A job can therefore be called again on the same day, also after an error that came once a message was already sent, or after a crash before `Done` was recorded. **Every job must be safe to repeat.** The digest is, because it stores its list before sending, marks each concept once Telegram confirmed it, and sends only the rest. A day that ends without `Done` is not made up for: the next call gets the new day.

Every job has its own hour parameter; the digest and the cards job both get `LEARN_DAILY_HOUR`. Jobs due in the same round run in the order they were registered, so the digest comes before the cards.

**Shared edits.** This track makes every edit both tracks need, and track F makes none of them:
- `telegram/Cargo.toml`: the `learn-core`, `learn-graph` and `rusqlite` dependencies;
- `BotError::Graph`;
- `Dockerfile` and `Dockerfile.dockerignore`, so the image compiles `learn/core` and `learn/graph` for real;
- `telegram/src/learn/mod.rs`, which already declares `pub mod review;`. `review.rs` ships as an empty file that track F fills, so it does not have to touch `mod.rs`;
- `owner.rs`, `daily.rs`, `poll.rs` and `router.rs`;
- the settings in `e2e/compose/compose.yaml`;
- in `World`: the clock, the owner and the daily jobs; in `FakeTelegramApi`: the switch that makes a send or an edit fail;
- migration V5. Track F adds no migration.

### New tables (V5)

| Table | Columns | Notes |
| -- | -- | -- |
| `digest_entry` | day, position, concept, confirmed | primary key (day, position); concept references `concept(slug)`; confirmed is 0 or 1. One row per picked concept. `confirmed` becomes 1 once Telegram accepted that concept's message. |
| `daily_run` | job, day | primary key (job, day). A row means the job is done for that day. For `digest` it means every concept of that day's list was confirmed or rejected. |

The list is stored before sending, so a tap always finds its row. A later try the same day uses the stored list, whatever was imported since. A concept counts as shown when one of its rows is confirmed; `daily_run` no longer plays a part in that, so the `DIGEST_JOB` name moves from `learn-graph` to the digest module in `telegram`.

The `confirmed` column goes into V5 itself, not into a V6: V5 is uncommitted and has never run outside tests. A local development database that already ran the first V5 has to be deleted.

## Files  (agreed)
Now. Source: [files-now.mmd](files-now.mmd)

```
storage
└── migrations
    └── V4__add_vocabulary_graph.sql
learn
├── core/src/html.rs
└── graph/src
    └── concepts.rs
telegram/src
├── main.rs
├── poll.rs
└── router.rs
e2e/smoke/src
```

After. Source: [files-after.mmd](files-after.mmd)

```
storage
├── src/migrations.rs CHANGED
└── migrations
    ├── V4__add_vocabulary_graph.sql
    └── V5__add_digest_and_daily_run.sql NEW
learn
├── core/src/html.rs CHANGED
└── graph/src
    ├── concepts.rs
    ├── digests.rs NEW
    └── daily_runs.rs NEW
telegram
├── Cargo.toml CHANGED
├── src
│   ├── main.rs CHANGED
│   ├── poll.rs CHANGED
│   ├── router.rs CHANGED
│   ├── error.rs CHANGED
│   └── learn NEW
│       ├── mod.rs
│       ├── owner.rs shared
│       ├── daily.rs shared
│       ├── digest.rs
│       ├── rank.rs
│       └── review.rs empty, for track F
└── tests/specs
    ├── learn NEW
    └── support CHANGED
e2e
├── compose/compose.yaml CHANGED
├── smoke/src/main/.../BotDatabase.kt CHANGED
└── smoke/src/smoke/.../DigestSmokeSpec.kt NEW
Dockerfile CHANGED
Dockerfile.dockerignore CHANGED
deploy/README.md CHANGED
```

- `learn/core/src/html.rs`: `Digest` and `render_digest` are removed, nothing else uses them. A renderer for one `Candidate` replaces them.
- `telegram/Cargo.toml` gains `learn-core` and `learn-graph`, and `rusqlite` moves from its dev-dependencies to its dependencies, for `Learn::db`; `BotError` gains a `Graph` variant.
- `Dockerfile` and `Dockerfile.dockerignore` must copy the real sources of `learn/core` and `learn/graph`. Today they are empty placeholders, so the image would not compile.
- `e2e/compose/compose.yaml` sets `TELEGRAM_OWNER_ID: "1"` (Alice) and `LEARN_DAILY_HOUR: "0"`, so the digest is due at any time of day.
- `BotDatabase.kt` gains a function that inserts a candidate and its usage. It is the only file `SourceRulesSpec` lets mention SQLite, and `learn-import` is not in the image yet.
- `deploy/README.md` says to add `TELEGRAM_OWNER_ID` to `/opt/split/.env`. `deploy/compose.yaml` needs no change, it already loads that file.
- `docs/vocabulary-bot-plan.md` gets the two tables.

## Rules  (agreed)

### When the day's concepts go out

| ID | digest hour passed (UTC) | day done | something to send | Telegram | result |
|----|----|----|----|----|----|
| R1 | no | any | any | - | nothing is sent |
| R2 | yes | yes | any | - | nothing is sent |
| R3 | yes | no | no | - | nothing is sent; looks again next round |
| R4 | yes | no | yes | accepts each one | one message per concept in the owner's private chat, in order; each is marked confirmed; the day is recorded |
| R5 | yes | no | yes | fails at one, and it is not a rejection (R31) | sending stops there; logged; from 10 minutes later the concepts not confirmed are sent, in order |

Examples, digest hour 7:
- 06:59:59 nothing; 07:00:00 sent; 23:59:59 sent, if the day is not done yet.
- Sent at 07:00, the bot restarts at 09:00: nothing more that day.
- Nothing to send at 07:00, import at 10:05: sent on the next round. Import at 10:05 after the day is done: sent tomorrow.
- The bot is down all of 28 December and starts on the 29th at 08:00: one list of at most 5, for the 29th.
- Five concepts, the third send fails at 07:00:00: two messages are in the chat. Nothing at 07:09:59. At 07:10:00 the third, fourth and fifth arrive; the first two are not repeated.
- The first send fails: the chat stays empty, and all are sent at 07:10:00.
- The third fails all day: tomorrow's list can hold the third, fourth and fifth again, never the first two. It is picked anew, so a more important new concept can come before them.
- The bot dies after the fifth was confirmed but before the day was recorded: after the restart nothing is sent and the day is recorded.
- R28: jobs due in the same round run in the order they were registered, digest first. A job that fails does not hold back the ones after it.

### When Telegram refuses a concept

| ID | Telegram's reply to a send | what it is | result |
|----|----|----|----|
| R31 | `ok: false`, code 400, any reason but "chat not found" | a rejection of this one message | logged; the concept stays unconfirmed; the next concept is sent; the day can still be done |
| R32 | `ok: false`, code 400 with "chat not found", or any other code (401, 403, 404, 429, 5xx) or none | the account, the token, the rate or Telegram itself | sending stops, as in R5 |
| R33 | no reply, or a reply that is not Telegram's JSON | Telegram is unreachable | sending stops, as in R5 |

- R34: the log line of a refused send holds Telegram's own code and reason, and for a rejection also the concept's slug. It never holds the bot token. Example: `Telegram rejected the concept lock-file: 400 Bad Request: can't parse entities`.
- The reason text is compared without regard to case, only for "chat not found". Telegram answers with it when the owner never wrote to the bot; if Telegram ever rewords it, the day's concepts are tried again the next day instead of after 10 minutes.
- A rejected concept is not tried again the same day once the day is done. If the day is not done, because of R32 or R33, the later try includes it, like every concept not confirmed.

Examples, five concepts:
- The second is rejected: the first, third, fourth and fifth are in the chat, the day is done, nothing more is sent that day. The next day the second is picked again, by priority.
- All five are rejected: the chat stays empty, the day is done, all five are eligible the next day.
- The only one is rejected: the same, and no try every 10 minutes.
- The second is rejected and the fourth gets 429: the first and third are in the chat. At 10 minutes the second, fourth and fifth are tried.
- 403 "bot was blocked by the user" or 400 "chat not found" on the first: nothing more is tried for 10 minutes, so once you send `/start` the concepts arrive the same day.

### What it picks

| ID | status | a message of it was confirmed before | result |
|----|----|----|----|
| R6 | candidate | no | eligible |
| R7 | candidate | yes | not picked |
| R8 | kept, skipped or known | any | not picked |

- R9: eligible concepts are ordered by `concept_rank.priority`, highest first, ties by slug (the order of `ConceptRepository::ranked`). The first 5 are picked and sent in that order; the rest wait for the next day.
- R30: a message is the term as a heading, then the definition, then the example in italics, all visible, with no `<details>` and no number. An empty example leaves its line out. HTML in the texts is escaped.
- R10: a definition or an example longer than 1,000 characters is cut to 1,000 characters, the last one being `…`.

Examples:
- 1 eligible: 1 message. 5: 5. 6: 5 today, 1 tomorrow. 12: 5, 5, 2.
- Concepts imported on three different days (laptop was off) are picked together, by priority.
- 1,000 characters: unchanged. 1,001: cut.

### What a tap does

| ID | who and where | the row is stored | decision | result |
|----|----|----|----|----|
| R11 | owner, private chat | yes | different from the current one | status stored; that message redrawn from the database with the decision in its heading and ✓ on its button; tap answered silently |
| R12 | owner, private chat | yes | same as the current one | status unchanged; message redrawn; tap answered silently |
| R13 | owner, private chat | no, or unreadable data | - | alert "This digest is no longer available."; nothing stored |
| R14 | anyone else, or any other chat | any | any | the existing router handles it as today (alert "This split is no longer active."); nothing stored |

- R29: a tap by the owner in the private chat whose data starts with `learn:` but whose prefix nobody registered gets the alert "This message is no longer available.", and never reaches the split flow. Examples: `learn:card:7:good` before track F is merged, `learn:nosuch:1`, `learn:`.
- R15: every message has one row of three buttons, `Keep`, `Skip`, `Know it`; the current decision's button starts with `✓ `. All three stay after a decision.
- R16: if Telegram refuses the redraw, the tap is still answered, so the button does not keep spinning.

### `/rank`

| ID | account | chat | result |
|----|----|----|----|
| R17 | owner | private | the ranking table |
| R18 | owner | group | ignored, like any unknown command today |
| R19 | anyone else | private | today's "I only work inside group chats — add me to one first." |
| R20 | anyone else | group | ignored, like any unknown command today |

- R21: skipped concepts are left out; candidates, kept and known ones are shown, first 20 by priority.
- Examples: 0 concepts, or only skipped ones: "No concepts yet." 20: all. 21: the first 20.

### Settings

| ID | `TELEGRAM_OWNER_ID` | result |
|----|----|----|
| R22 | missing or blank | the split bot runs as today; no digest; `/rank` is an unknown command for everyone |
| R23 | a positive whole number | the features are on for that account |
| R24 | anything else (`0`, `-5`, `@me`) | the bot refuses to start and names the variable |

| ID | `LEARN_DAILY_HOUR` | result |
|----|----|----|
| R25 | missing or blank | 7 |
| R26 | 0 to 23 | that hour, UTC |
| R27 | anything else (`-1`, `24`, `7:30`) | the bot refuses to start and names the variable |

## Invariants  (agreed)
- I1: once Telegram confirmed a concept's message, no other message is sent for that concept, and no UTC day lists more than 5 concepts, whatever restarts and failures happen.
- I2: a tap changes only the concept its message shows, however old the message is and whatever was imported since.
- I3: after any sequence of taps, every message shows the stored status of its concept, and a tap never changes another concept's message.
- I4: an update that is not from the owner in the owner's private chat never reads or changes vocabulary data and never gets a vocabulary message.
- I5: a daily job that fails or panics stops neither the updates nor the other daily jobs.
- I6: every candidate that Telegram accepts gets a confirmed message sooner or later; none is dropped because of a failed send, a day off or the limit of 5.

## Enforcement map  (agreed)
Specs are in `telegram/tests/specs/learn/` unless another place is named. They use `World`, with the clock, the owner and the daily jobs added to it, and a way to make `FakeTelegramApi` fail a send or an edit. They assert on `w.chat()`.

| ID | item | mechanism | test name |
|----|------|-----------|-----------|
| R1-R3 | nothing to send | table test, one case per row and example | `nothing is sent before the hour, on a finished day, or without candidates` |
| R4, R30, digest | the messages | chat transcript, and the chat id of every send | `each candidate gets its own message in the owner's private chat, by priority` |
| R30 | one concept's HTML | `learn/core/tests/html.rs`: undecided, each decision, no example, escaping, line breaks | `a concept shows its term, definition and example`, `a decided concept shows the decision in its heading` |
| R5 | failed send | fake that fails the nth send (first and third of five), clock moved to 9:59 and 10:00 minutes later | `after a failed send only the missing concepts are sent, ten minutes later` |
| R5, I6 | failure all day | the third fails all day, then the next day | `concepts not confirmed come back the next day and confirmed ones do not` |
| R31, I6 | a rejected concept | table test: the first, the second, the last, the only one, all five rejected; transcript that day, a round 10 minutes later, and the next day | `a rejected concept is skipped and tried again the next day` |
| R31, R32 | rejected, then stopped | second rejected, fourth rate-limited, clock moved 10 minutes | `a stop after a rejection tries every missing concept again` |
| R32, R33 | what stops | table test: 401, 403, 404, 429, 500, no code, 400 "chat not found" in two spellings, unreachable; nothing is sent after it, and all arrive after 10 minutes | `anything but a rejected message stops the sending` |
| R34, R32, R33 | Telegram's reason | `telegram/tests/specs/http_api.rs`, both send methods against `MockTelegram`: code and reason in the error text, no token in it; a reply that is not JSON; no code | `a refused send says why`, `a refused send never shows the token` |
| R34 | the log line itself | review: it goes to stderr with `eprintln!`, which the specs do not capture; the error text in it is tested above | review |
| mark 3 | five rejected every day | two days with five rejected concepts and a sixth below them, then the five are accepted | `concepts below five rejected ones wait until those are accepted` |
| end of R4 | died before recording | all rows confirmed, no `daily_run` row, bot restarted | `a list that is fully confirmed is recorded without sending` |
| late import | example of R3 | transcript | `an import after an empty morning is still sent that day` |
| late import | example of R3 | transcript | `an import after the day is done waits for the next day` |
| day off | example of R4 | clock moved over a day | `a day the bot was down is not made up for` |
| R6-R9, I6 | selection | repository test in `learn/graph/tests/digests.rs`, cases 0, 1, 5, 6, 12 | `only candidates not shown before are picked, five at most, by priority` |
| R6, R7 | what counts as shown | repository test: a list with some rows confirmed | `a concept counts as shown once its own message is confirmed` |
| R10 | long text | table test, 1,000 and 1,001 | `a long explanation is cut` |
| R11, keep, skip, know | decision | table test over the three buttons with two messages in the chat: transcript, then status, then `/rank` | `a tap stores the decision and shows it in the same message` |
| R12, R15, change | second tap | transcript | `another tap on the message replaces the decision`, `tapping the same decision again changes nothing` |
| R13 | dead position | table test: unknown day, position 0, position 6, unknown decision, garbage | `a tap on a digest that is gone says so` |
| R14, R18-R20, I4, stranger | the guard | table test over account x chat x (`/rank`, tap) through the full router, comparing with a router without owner routes, and the vocabulary tables before and after | `everyone else sees the bot they see today` |
| R29 | unknown prefix | table test through the full router, with the examples of R29; a registered second prefix next to them reaches its own handler | `a learn button nobody handles says so and never reaches the split flow` |
| R16, mark 2 | refused edit | fake fails one edit, then a second tap | `a decision survives a failed redraw and the next tap shows it` |
| R17, R21, rank | ranking | transcript, cases 0, 20, 21, skipped | `rank shows the top twenty without skipped concepts` |
| R22-R27 | settings | table test on the parsing functions, which take the value as an argument like `telegram_api_base_url` | `the owner setting is off, an account, or an error`, `the daily hour is a UTC hour` |
| R22 | features off | transcript through a router without owner routes | `without an owner the bot is the split bot` |
| I1 | nothing twice | 12 candidates; the bot is restarted before every round of two simulated days, with some sends refused; each concept is sent successfully at most once and each day lists at most 5 | `restarts and failures never repeat a confirmed concept` |
| mark 1 | lost answer | fake shows the second of three messages, then returns an error; only that one is repeated; tap both copies | `both copies of a repeated concept work` |
| I2 | right concept | send the next day's concepts, then tap a message of the first day | `an old message still decides its own concept` |
| I3 | message equals database | exhaustive: all 216 sequences of 3 taps over 2 messages and 3 decisions; no new test dependency | `after any taps every message shows what is stored` |
| I5 | isolation | a failing job, a panicking job and a good one, in `telegram/tests/specs/poll_loop.rs` | `a failing daily job stops neither the updates nor the other jobs` |
| shutdown | stop signal | `poll_loop.rs` | `daily jobs are skipped once a stop was requested` |
| R28 | job order | two recording jobs due in one round, the first one succeeding and then failing | `jobs due together run in the order they were registered` |
| shared jobs | outcomes and hours | two jobs with different hours; one case per row of the outcome table, counting calls | `two daily jobs keep their own hours and days`, `a job's outcome decides when it runs again` |
| shared routes | several commands and prefixes | two commands and two prefixes registered | `each owner command and button reaches its own handler` |
| V5 | migration | `storage/tests/database.rs`: a V4 database with concepts upgrades and keeps them | `the vocabulary survives the digest migration` |
| states | reachability | every arrow of both state drawings is walked by a test above; no typestate, because the states live in SQLite | review |
| digest, keep, skip, know, change, rank, split | the whole bot in Docker | `DigestSmokeSpec`: two concepts, two messages, Keep on the first, Know it and then Skip on the second, `/rank`; the rest of the suite is the check for split | `the owner decides on the day's concepts` |

Finish with `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `./gradlew check` and `./gradlew :e2e:smoke:test`.

## Open questions
None open. Answered by the lead agent's review, then by the owner's change request:

- [x] Q1 resolved: V5 adds `digest_entry` and `daily_run`. V1 to V4 stay untouched, and track F adds no migration.
- [x] Q2 resolved: "the day's candidates" are every candidate not shown yet. The owner lowered the limit from 10 to 5 a day.
- [x] Q3 resolved: an undecided concept is not sent again; its old message still works.
- [x] Q4 resolved: the buttons stay after a decision, with a ✓, so a wrong tap can be undone. A kept concept can become skipped after its card exists, so track F reads the current status.
- [x] Q5 resolved: a second copy after a lost answer is acceptable (mark 1). It is now one concept, not the whole list.
- [x] Q6 resolved: a stale message after a refused edit is acceptable (mark 2); the next tap redraws it.
- [x] Q7 resolved: 07:00 UTC, changeable with `LEARN_DAILY_HOUR`, which the digest and the cards job share.
- [x] Q8 resolved: others who type `/rank` in private get today's reply.
- [x] Q9 resolved: `/rank` leaves out skipped concepts and stops at 20 rows.
- [x] Q10 no longer applies: there is no list heading any more.
- [x] Q11 resolved: a missing `TELEGRAM_OWNER_ID` switches the features off.
- [x] resolved: `review.rs` ships empty and declared, because track F must edit neither `mod.rs` nor anything in `main.rs` beyond its three lines.
- [x] resolved, owner: one message per concept, everything visible, no numbers.
- [x] resolved, left to this spec: the callback data stays `learn:digest:<day>:<position>:<decision>`, because a slug can exceed 64 bytes. The list renderer in `learn-core` is removed, because nothing else uses it.
- [x] resolved: V5 gets the `confirmed` column in place, because it is uncommitted and never ran on the server.
- [x] resolved, lead: a concept whose message Telegram rejects is skipped, logged with Telegram's reason, and tried again the next day; sending still stops when Telegram is unreachable or rate-limiting. This replaces "stop at the first failure, whatever the reason".
- [x] resolved, left to this spec: a rejection is code 400, except "chat not found", which is about the account. Without that exception an owner who sends `/start` late would wait a day.
- [x] resolved, left to this spec: five concepts that are always rejected can hold up the rest (mark 3). Avoiding it needs one more stored value for a case nobody has seen.
