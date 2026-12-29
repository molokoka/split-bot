# Test fixture conventions

How the `telegram` crate's test fixtures are built, and why. The specs live in one test binary,
`telegram/tests/specs/`, with the shared fixtures under `telegram/tests/specs/support/`.

## One world per test: `World`

Every spec needs the same things to resolve who's who — the repositories, an `IdentityResolver`
and a `FakeTelegramApi` — and most need the real handlers wired to them. `World`
(`support/world.rs`) builds all of that once, against a fresh database, so a test starts with
`let w = World::new();` and drives the bot the way people do:

```rust
w.alice_and_bobby_in_group();
w.split("alice", "90 dinner @bobby");
w.tap("alice", "Exact", None);
w.reply_to_prompt("alice", "50");
assert_eq!(w.chat(), "...");
```

A test that exercises one handler directly (a command spec, the callback handler spec) builds the
handler from the world's fields — `w.group_repository.clone()`, `w.api.clone()` — rather than
growing a fixture of its own.

The database is SQLite's `:memory:`: a world holds a single `Rc<Connection>` that every repository
shares, so nothing ever opens a second connection that would see a different, empty database. The
`storage` tests use temp files instead, because they reconnect to check what survives a restart.

## Assert on the chat, not on stored fields

`FakeTelegramApi` records every send, edit, delete and alert in order, and `render_chat`
(`support/transcript.rs`) turns that into what someone scrolling the chat would see: an edited
message shows its latest text where it was first sent, a deleted one is gone, keyboards render as
`[labels]`. A split-flow test asserts on `w.chat()` (or `w.chat_tail(n)` for its own slice), so it
reads as a transcript. Stored fields are checked only where the chat can't show them.

## Raw HTML in low-level specs, the readable chat in stories

The vocabulary bot sends HTML. `w.chat()` shows its source, for specs that pin the exact message.
`w.readable_chat()` shows what the owner sees: `# ` before a heading, `(hidden: ...)` for a spoiler, a
table as aligned columns. It panics on a tag it doesn't know. Journeys and smoke specs use it, and tap
a message by its heading: `w.owner_taps_on("lock file", "Keep")`.

`World` starts the vocabulary features with `learn::install`, the same call `main.rs` makes, so a
spec never lists commands, buttons or jobs itself.

## Building a cast: `personas()`

```rust
let group = w.personas().alice().bobby().in_group(); // both become real group members
let group = w.personas().alice().bobby().known();    // both resolved, neither is a member
```

`in_group()`/`known()` return a `GroupOf` with **named** accessors (`group.alice()`,
`group.bobby()`, `group.group_id`) — never a tuple. Destructuring by position would silently swap
people if a chain were reordered; named accessors can't.

## The world remembers "the" group

`personas().…in_group()`/`.known()` and `alice_and_bobby_in_group()` record the group on the world.
Helpers that build contexts (`command_context`, `callback_context`, `reply_context`, `tap`) read it
from there instead of taking a `group_id` parameter — don't thread the group through every call
once the world already knows it.

## Never hard-code a participant's position

The production callback data encodes *positions* in a keyboard (`split_pick_data(index)`), but a
test should never hand-type that index — it silently drifts out of sync with the participant list,
and forces the reader to count. Derive it, and name the person at the call site:

```rust
fn pick(w: &World, participant: &MemberId, tapped_by: &MemberId, message_id: i64) {
    let index = w.current_flow().unwrap().participant_ids.iter().position(|it| it == participant).unwrap();
    tap(w, tapped_by, message_id, &split_pick_data(index));
}
```

Better still, tap by the label a person can see — `w.tap("alice", "@bobby", None)` — and let the
world look up the callback data from the keyboard on screen. When two open flows show the same
label, the test must say which message it means (`Some(message_id)`); `tap` fails rather than
silently picking one.

## Don't vary a value nothing checks

`callback_query_id` is Telegram's opaque per-tap correlation id. The world always sends `"cbq1"`;
only the tests that check it's echoed back look at it. If nothing asserts on a value, don't give
it a second hard-coded variant.

## One member, one name: `bobby`, never `bob`

There is one canonical second persona, `bobby` (member `"2"`, display name `Bob`). Telegram's
mention pattern requires at least 5 characters (`@([a-zA-Z][a-zA-Z0-9_]{4,31})`), so `@bob` could
never be mentioned at all — and one member can't have two names depending on which test resolved it
first. Use `bobby` everywhere, including scenarios that never parse a mention. (A few command specs
resolve a member with username `bob` directly, as the Kotlin specs they were ported from did; that
member is only ever named in output, never mentioned.)

## Asymmetric membership: fall back to `joined()`

`in_group()` joins *everyone* resolved so far. For "alice is a member, bobby is merely known",
compose it locally rather than complicating the chain:

```rust
fn alice_in_group_with_bobby_known(w: &World) -> GroupOf {
    let group = w.personas().alice().bobby().known();
    w.joined(&group.group_id, &[group.alice()]);
    group
}
```

## Fakes for the edges

- `FakeTelegramApi` (`support/fake_api.rs`) stands in for the HTTP client and hands out message ids
  from 1, so transcripts are stable.
- `FakeIdentityResolver` (`support/fake_identity.rs`) returns ids equal to the external ones and
  records what it was asked, for the router specs.
- `MockTelegram` (`support/http_server.rs`) is a one-thread HTTP server for the real
  `HttpTelegramApi`, recording each request's method, path and body.
