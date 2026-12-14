# Kubernetes smoke tests
Status: built
Size: large: two Gradle modules (`e2e:fake-telegram`, `e2e:smoke`), a k8s overlay with a sidecar image, a change to the bot's `main()`, and outside tools (kind, kustomize)

## Intent  (agreed)
As the bot's developer, I want one command (`./gradlew :e2e:smoke:test`) that deploys the production image and manifests to a local kind cluster and talks Telegram to the bot from outside the bot but within the test, so that I have a black-box safety net that will still hold when the bot is rewritten.

A namespace per test would cost 20–60 s of setup per test (apply, two rollouts, JVM start, port-forward, delete), more than the tests themselves. So the suite deploys one namespace per run and isolates tests by resetting data before each one, the way the reference GC test (`gradleGcTest`, seen in a video) reuses a fixed user and resets in hooks. The bot is the black box; its SQLite file is setup plumbing, which the tests may wipe and count, but never assert on instead of the chat.

## Approaches  (agreed)
Isolation between tests:
- Namespace per test: perfect isolation, 20–60 s per test. Rejected as too expensive for every test.
- Fresh identities per test (unique chat ids, user ids, usernames like `@alice_7k`, mapped back when rendering): no DB access, but every transcript goes through a mapping layer, and the bot looks members up by `@username` alone, so names must be unique per test. Rejected for the simpler fixed-cast model.
- **Chosen: fixed cast and group (`@alice`, `@bobby`, group `-100`), and a reset of the bot's DB and the fake's chat state before each test.**

Reaching the bot's SQLite (a file in the bot pod, WAL mode, image without `sqlite3`):
- Test-only HTTP endpoint in the bot behind an env flag: fastest (~10 ms), but the bot has no HTTP server today, so it adds Ktor server and a dormant code path to the production image. Revisit if the bot gets a `/health` endpoint.
- Delete the file and restart the bot per test: pays a JVM start per test, the cost being removed.
- **Chosen: a `sqlite` sidecar in the bot pod, e2e overlay only, used through `kubectl exec`.** No bot change; ~150–300 ms per call, which is `kubectl exec` overhead and only paid by the harness, never by the bot.

Test framework: keep Kotest (every module uses it), shaped like the reference test: a capture-logs annotation, a registered integration extension, lazy clients taken from the cluster helper, and an `afterTestHooks` list.

## Out of scope  (agreed)
- CI / GitHub Actions: local Mac only.
- Scenarios beyond the four: equal split, exact split, persistence across a bot restart, concurrent splits.
- Real Telegram, the Scaleway cluster.
- Load and performance measurement, failure injection. The concurrency test checks correctness under a burst, not throughput.
- Any import from `core`, `storage`, or `telegram`.
- Asserting on SQLite in place of the chat. The DB is reached only for the reset and for optional counts next to a chat assertion.
- Fixed `sleep`s as a way to wait for the bot.
- Running specs in parallel. Tests run one at a time against the shared namespace.

## Test shape  (agreed)
```kotlin
@CaptureK8sLogs
class SplitSmokeSpec : StringSpec({
    val k8s = extension(K8sIntegrationTestExtension())
    val afterTestHooks = mutableListOf<suspend () -> Unit>()

    val cluster by lazy { k8s.cluster }
    val chat by lazy { cluster.telegramChat(GROUP_ID) }
    val db by lazy { cluster.botDatabase() }

    afterTest {
        coroutineScope { afterTestHooks.map { async { it() } }.awaitAll() }
        afterTestHooks.clear()
    }

    "equal split" {
        chat.givenCast(ALICE, BOBBY)
        chat.say("alice", "/split 90 dinner @bobby")
        chat.tap("alice", "Equal")
        chat.rendered() shouldBe """..."""
        db.count("expense") shouldBe 1
    }
})
```
- `@CaptureK8sLogs`: on a failed test, prints the bot's and the fake's logs since the test started (`kubectl logs --since-time`), so a shared namespace still gives per-test logs. It is a plain annotation that `K8sIntegrationTestExtension` reads off the spec class, so nothing depends on the order Kotest runs extensions in.
- `K8sIntegrationTestExtension`: resets before each test (R27, R28), checks unhandled calls after it (I7), exposes `cluster` (the run's `RunNamespace`).
- `cluster.telegramChat(chatId)`: the existing `TelegramChat`, bound to the run's control client.
- `cluster.botDatabase()`: `BotDatabase`, a thin wrapper over `kubectl exec -c sqlite` with `count(table)` and `query(sql)`; output parsed from `sqlite3 -json`.

## Flow - sequence  (agreed)
One namespace per run, created in `beforeProject` after the cluster setup, and deleted in `afterProject` (or left for the leftover sweep if the run is killed). The kind cluster outlives runs only to save the time it takes to create.
The production manifests live in `k8s/base` and the test overlay in `k8s/overlays/e2e`. The overlay adds the fake Telegram Deployment and Service (`fake-telegram.yaml`), the `sqlite` sidecar container in the bot pod (same `/data` volume), drops the bot's CPU limit, and starts the bot at 0 replicas. The production deploy still applies the base manifests one by one and never sees the sidecar.
The bot and fake images copy apps Gradle installed on the host. The sidecar image is `e2e/sqlite-sidecar/Dockerfile` (alpine + `sqlite`; its entrypoint is a shell that sleeps and exits on SIGTERM, because a bare `sleep` as PID 1 ignores SIGTERM and stalls every bot pod stop for the 30 s grace period), built and `kind load`ed with the others, so the cluster pulls nothing from the internet.
- [flow-1.mmd](flow-1.mmd): per run. Check tools and Docker, reuse or create `split-e2e`, wait for its API, sweep leftover namespaces, build and load three images, then create the run namespace: apply, fake rollout, scale bot, bot rollout, port-forward, wait for `botPolling`. At the end delete the namespace, and the cluster only if this run created it.
- [flow-2.mmd](flow-2.mmd): per test. Check the port-forward is alive, wait until every queued update is confirmed (R29), reset the fake (R27) and the DB (R28), run the test, check unhandled calls, print logs since the test started on failure.
- [flow-3.mmd](flow-3.mmd): one user action.
- [flow-4.mmd](flow-4.mmd): persistence. The restart happens in the shared namespace; later tests start from a reset DB and an already-polling new pod, so they see no difference.
- Concurrent splits (no diagram): post N `/split` messages without awaiting each, await the highest update id, tap `Equal` on the drafts by message id, then assert the payers, the expense count and `/balance`.

## Lifecycle - state  (agreed)
- [lifecycle-1.mmd](lifecycle-1.mmd): now the run's namespace, Starting → Ready → Deleting, every failure through Failed (logs printed). `restartBot` loops on Ready. Per test, Ready → Resetting → Ready, and a failed reset fails that test only.
- [lifecycle-2.mmd](lifecycle-2.mmd): an update in the fake, Queued → Delivered → Confirmed. The fake reset never touches it.

## Abstractions - class  (agreed)
- [abstractions-1.mmd](abstractions-1.mmd): lifecycle side. `ProjectConfig` (at `io.kotest.provided`, so it also applies to a single spec run from the IDE) drives `Cluster`, then `RunNamespace` (one per run). Every kubectl call still goes through `Kubectl`, every process through `CommandRunner`.
- [abstractions-2.mmd](abstractions-2.mmd): test side. `SplitSmokeSpec` registers `K8sIntegrationTestExtension` and `CaptureK8sLogs`, takes `TelegramChat` and `BotDatabase` lazily from the cluster helper.
- [abstractions-3.mmd](abstractions-3.mmd): fake Telegram. `ControlSide` has `reset()`: `ChatLog` clears, `UpdateQueue` keeps its ids, H and confirmed set.

Dependency direction: `e2e:smoke` and `e2e:fake-telegram` depend on no project module, and `telegram` depends on neither.

## Rules

Run setup (`Cluster`, `ProjectConfig`)  (agreed)

| ID | tools on PATH | docker daemon | `split-e2e` at start | `E2E_KEEP_CLUSTER` | result |
|----|---------------|---------------|----------------------|--------------------|--------|
| R1 | one missing | any | any | any | fail before anything else: "`<tool>` not found, install it with `brew install <tool>`" |
| R2 | all | not running | any | any | fail: "Docker isn't running, start Docker Desktop or run `colima start`" |
| R3 | all | running | exists | any | reuse it, and never delete it at the end |
| R4 | all | running | absent | unset | create it, and delete it at the end |
| R5 | all | running | absent | set | create it, and keep it at the end |
| R6 | all | running | any | any | wait for the cluster's API (R26), delete every namespace labelled `app.kubernetes.io/part-of=split-e2e`, then build all three images and `kind load` them, then create the run namespace |

Fake Telegram: `getUpdates` (H = highest offset the fake has seen, starting at 0)  (agreed)

| ID | offset | queued updates with id >= max(offset, H) | result |
|----|--------|------------------------------------------|--------|
| R7 | absent | some | return them, H unchanged |
| R8 | given | some | H = max(H, offset), confirm every id < H, return the rest |
| R9 | any | none | hold until one is queued or `timeout` seconds pass, then return `[]` |
| R10 | any | none, `timeout` = 0 | return `[]` at once |

Fake Telegram: control and unknown calls  (agreed)

| ID | call | condition | result |
|----|------|-----------|--------|
| R11 | `GET /control/await?updateId=N` | N confirmed | 200 |
| R12 | `GET /control/await?updateId=N` | N not confirmed within the await timeout | 408 |
| R13 | `GET /control/await?updateId=N` | N never enqueued | 404 |
| R14 | any `/bot{token}/<method>` | method not in the table of handled methods | 404 `{"ok":false}`, recorded as unhandled |
| R15 | `editMessageText`, `deleteMessage` | message id unknown in that chat | 400 `{"ok":false}`, recorded as unhandled |
| R16 | `GET /control/health` | the bot has called `getUpdates` since the fake (or, after `restartBot`, the new pod) started | 200 `{"botPolling":true}`, otherwise 200 `{"botPolling":false}` |
| R17 | any message, user or bot | | `message_id` is the chat's next number, starting at 1 after the fake starts or resets, and shared by users and the bot |
| R27 | `POST /control/reset` | every queued update confirmed | clear every chat's timeline and message counter, callback taps and unhandled calls; keep update ids, H and the confirmed set; 200 |
| R27a | `POST /control/reset` | some update not confirmed | 409, nothing cleared |

Per-test reset (`K8sIntegrationTestExtension`)  (agreed)

| ID | step | result |
|----|------|--------|
| R28 | DB reset | one `kubectl exec -c sqlite` running, in one transaction, `DELETE FROM` every table in `sqlite_master` with `type='table'` except `flyway_schema_history` and `sqlite_%`. Table names come from the DB, not a list in the test code |
| R29 | R27a answers 409 | retry the reset until it answers 200 (deadline R25), so the bot isn't mid-batch when its tables are cleared |
| R30 | port-forward dead before a test | fail that test with "kubectl port-forward to fake-telegram exited"; later tests fail the same way (no re-forwarding) |

Driving the chat (`TelegramChat`)  (agreed)

| ID | action | visible matches | result |
|----|--------|-----------------|--------|
| R18 | `tap(actor, label)` | exactly one button with that label | send a callback_query for that message and its callback data, then await |
| R19 | `tap(actor, label)` | none | fail, printing the rendered chat |
| R20 | `tap(actor, label)` | more than one, no `onMessage` | fail, naming the message ids, printing the rendered chat |
| R21 | `replyToPrompt(actor, text)` | a force-reply prompt is visible | reply to the newest one, then await |
| R22 | `replyToPrompt(actor, text)` | no prompt | fail, printing the rendered chat |
| R31 | `sayAll(messages)` | | post every message without awaiting each, then await only the highest update id |
| R32 | `messagesShowing(label)` | | the ids of the messages that currently show a button with that label, in message order |

Timeouts (no fixed sleeps; each is a deadline on a condition)  (agreed)

| ID | wait | deadline |
|----|------|----------|
| R23 | `kubectl rollout status`, per deployment | 180 s |
| R24 | health shows `botPolling` after apply or `restartBot` | 120 s |
| R25 | `/control/await` per user action, and R29 | 15 s |
| R26 | the kind cluster's API answers `/readyz`, before anything else talks to the cluster | 60 s |

Concurrent splits scenario  (agreed)
- N = 20. Alice sends 10 `/split 10 itemK @bobby`, Bobby sends 10 `/split 10 itemK @alice`, posted in one burst (R31).
- The drafts' prompt ("How should this be split?") doesn't name who started them, and only a split's author may choose its mode. So alice taps `Equal` on every draft (R32, by message id, since 20 drafts all show `[Equal]`, R20), which settles exactly hers, then bobby taps every draft still showing `[Equal]`. This works whatever order the bot handles the burst in.
- Assert: no draft still shows `[Equal]`; the payers come out 10 alice and 10 bobby; `db.count("expense") shouldBe 20`; `/balance` from alice answers "You're all settled up!" (each paid 100, each owes 100), with no "owes" line. No full transcript assertion, since arrival order is not fixed.
- Today the bot handles a batch one update at a time (`PollLoop.pollOnce`), so this checks batching, per-draft state and no lost or doubled updates, not parallel DB writes. It will also cover those if the bot ever handles updates in parallel.

Examples:
- R8 at the boundary, with update 5 queued: `getUpdates(offset=5)` returns update 5. `getUpdates(offset=6)` confirms it and returns `[]`, and `/control/await?updateId=5` then answers 200.
- R7 after a restart: H = 6, updates 5 and 6 are queued, and the new bot calls `getUpdates()` with no offset. It gets only update 6, because 5 was confirmed.
- R9: nothing queued and `getUpdates(timeout=30)`. An update posted 2 s later is returned at once, not after 30 s.
- R17: `[alice] /split 90 dinner @bobby` is #1 after a reset, and the bot's reply is #2.
- R20: two open splits both show `[Cancel]`, and `tap("alice", "Cancel")` fails with "\"Cancel\" appears on messages [#2, #6]".
- R27: test 1 ends after update 12 is confirmed. Reset clears chat `-100`. Test 2's first message is update 13, and message #1 in chat `-100`.

## Invariants  (agreed)
- I1: Every `kubectl` call the suite makes carries `--context kind-split-e2e`. The default context on this Mac is the Scaleway production cluster.
- I2: `e2e:smoke` and `e2e:fake-telegram` depend on no project module (`core`, `storage`, `telegram`). The suite reaches SQLite only through `BotDatabase` (the sidecar), and only to reset it and to count rows next to a chat assertion.
- I3: No test sees state from another test. Each test starts with empty bot tables, an empty chat timeline with message ids from 1, and no unhandled calls. Runs don't see each other's state: the run namespace is created fresh and deleted at the end.
- I4: The fake never delivers an update again once it has been confirmed, whether or not the bot restarted or the fake reset.
- I5: Within a chat, message ids are unique and strictly increasing across user and bot messages, between resets.
- I6: `/control/await` for update N never answers 200 before the bot has called `getUpdates` with an offset above N.
- I7: Every smoke test ends by asserting that `/control/unhandled` is empty.
- I8: Nothing in `e2e:smoke` waits by sleeping for a fixed time. Every wait is a deadline on a condition (R23–R26, R29).
- I9: The suite deletes the kind cluster only if this run created it (R3–R5).
- I10: With `TELEGRAM_API_BASE_URL` unset, the bot calls `https://api.telegram.org`, exactly as today.
- I11: A plain `./gradlew test` (or `check`) never runs the smoke tests. They run only through `:e2e:smoke:test`.
- I12: Update ids keep increasing across resets, so the bot's `getUpdates` offset never skips a new update.
- I13: `k8s/base` never contains the sidecar. Only `k8s/overlays/e2e` adds it.

## Risks  (filled at handoff, not reviewed section by section)
- **Production context.** The default kubectl context is Scaleway prod. All kubectl goes through `Kubectl`, which pins the context (I1).
- **Kustomize namespace override.** Verify with `kubectl kustomize` that every object lands in the run namespace and nothing creates or renames `split`.
- **Bot crash-loop at startup.** `main()` calls `setMyCommands` before polling. Wait for the fake's rollout before scaling the bot up.
- **SQLite from two containers.** WAL needs both processes on one host with shared memory for the `-shm` file; two containers in one pod on one volume satisfy that. The bot's busy timeout covers the brief lock during reset. Verify a reset while the bot idles in `getUpdates` doesn't log `SQLITE_BUSY`.
- **sqlite3 CLI pragmas.** The CLI starts with foreign keys off, so delete order doesn't matter. Keep it that way, or order deletes children-first.
- **File ownership.** The sidecar must run as the bot's user, or the reset can leave `-wal`/`-shm` files the bot can't write. The bot image runs as root, so the overlay sets the sidecar's `runAsUser: 0`.
- **Reset racing the bot.** R29 makes sure the bot has confirmed everything before the tables clear. A bot reply still in flight after the last confirmed update would land in the next test's chat; the after-test unhandled check and transcript assertions would show it.
- **Lint gates.** Lint is already red on main (see memory), so measure lint against main before blaming this branch.

## Enforcement map  (filled at handoff, not reviewed section by section)
| ID | item | mechanism | test name |
|----|------|-----------|-----------|
| R1–R6 | run setup | `Cluster` unit tests with a recording `CommandRunner`, one case per row | existing names, plus `the sidecar image is built and loaded with the others` |
| R26 | cluster API wait | `Cluster` unit tests with a recording `CommandRunner` | existing names |
| R7–R10 | `getUpdates` | `UpdateQueue` unit tests | existing names |
| R11–R17, R27 | control and unknown calls | Ktor `testApplication` tests of `FakeTelegramServer` | `reset clears chats but keeps update ids`, `reset with an unconfirmed update answers 409` |
| R18–R22, R31, R32 | chat driving | `TelegramChat` unit tests over Ktor `MockEngine` | `sayAll awaits only the highest update id`, `messages showing a label are listed in message order` |
| R28 | DB reset | `BotDatabase` unit test with a recording `CommandRunner`: one exec, `-c sqlite`, one transaction, table list from `sqlite_master` | `reset deletes from every table but flyway's in one exec` |
| R29, R30 | reset ordering | `K8sIntegrationTestExtension` unit tests with fakes | `reset waits for every update to be confirmed`, `a dead port-forward fails the test` |
| flow-1..4, concurrency | end to end | `./gradlew :e2e:smoke:test`, four green tests | `equal split`, `exact split`, `persistence across bot restart`, `concurrent splits keep every expense` |
| lifecycle-1 | run namespace | `RunNamespace` unit tests with a recording runner | `a failed setup prints both pod logs before deleting the namespace` |
| I1 | kubectl context | property test over `Kubectl` | `every kubectl command pins the kind context` |
| I2 | no project modules | source scan test, plus no `project(` in e2e build files | `e2e modules import no bot code` |
| I3 | isolation | end to end: every scenario's transcript starts at #1 and `equal split` asserts `db.count("expense") shouldBe 1` whatever ran before | — |
| I4–I6, I12 | fake ordering | Kotest property tests, now with resets interleaved | existing names, plus `update ids keep increasing across resets` |
| I7 | unhandled empty | `K8sIntegrationTestExtension` fails the test in `afterTest` | `an unhandled bot call fails the test` |
| I8 | no sleeps | source scan test | `smoke code waits only on conditions` |
| I10 | base URL default | `telegram` unit test | `base url defaults to api.telegram.org when unset` |
| I11 | not in `./gradlew test` | tester check: `./gradlew test --dry-run` does not list `:e2e:smoke:test` | — |
| I13 | sidecar only in e2e | test that `k8s/base` mentions no `sqlite` container | `production manifests carry no sqlite sidecar` |

## Open questions
- [x] Q1–Q10: resolved (cast via `/start` DMs, shared per-chat message ids, kind v0.33.0, prod default context, leftover sweep, Failed always deletes, redelivery after a crash, per-module DTO copies).
- [x] Q11 resolved: SQLite may be touched for setup and counts; assertions stay on the chat.
- [x] Q12 resolved: sidecar over a flagged endpoint in the bot.
- [x] Q13 resolved: keep Kotest, shaped like the reference test.
