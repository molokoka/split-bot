# Vocabulary bot: the words we use

The bot finds the concepts the owner asked about in Claude Code sessions, lets the owner choose
which to learn, and trains those with spaced cards. Code, specs, tests and agents use these words.

## From a session to the graph

**Exchange**: one question the owner typed in a session, with the assistant's answer. _Avoid_: turn, message, Q&A

**Mention**: how often a known concept's term appears in one session on one day. _Avoid_: usage, hit, occurrence

**Concept**: one thing worth knowing on its own, with a term, a definition and an example. _Avoid_: word, topic, tag, entry

**Term**: the written form of a concept, such as "lock file". _Avoid_: name, title

**Slug**: a concept's identity, such as `lock-file`; it never changes. _Avoid_: id, key

**Sighting**: a stored record that a concept was asked about or mentioned in a session on a day. _Avoid_: event, log

**Edge**: a directed link between two concepts, such as "asked after". _Avoid_: relation, connection

**Mined Day / Distilled Day**: what one day gave before / after Claude named the concepts. _Avoid_: batch, dump

## What the owner decides

**Owner**: the one Telegram account the vocabulary features answer. _Avoid_: user, admin, member

**Candidate**: a concept the owner has not decided on. _Avoid_: new, pending, suggestion

**Kept**: a concept the owner wants to learn; only these get cards. _Avoid_: accepted, active, saved

**Skipped**: a concept the owner does not want; `/rank` hides it. _Avoid_: rejected, deleted

**Known**: a concept the owner already knows; it needs no cards. _Avoid_: learned, done, mastered

**Digest**: the day's candidates, five at most, one message each. _Avoid_: newsletter, summary, report

## Learning

**Card**: a question about a kept concept, with a hidden answer. _Avoid_: flashcard, quiz, exercise

**Step**: where a card stands in the schedule of 1, 3, 7, 16 and 35 days. _Avoid_: level, stage, interval

**Due**: a card whose day has come. _Avoid_: pending, overdue

**Review**: one grading of one card: again, good or easy. _Avoid_: answer, attempt; a code review is always a "code review"

**Familiarity**: 0 to 1, how well a concept is known: 1 when Known, else its best card's step out of the last. _Avoid_: score, progress, mastery

**Priority**: how much a concept deserves attention now: used and linked a lot, not yet familiar. _Avoid_: weight, importance

**Daily Job**: work the bot does once a UTC day, remembered in `daily_run`. _Avoid_: cron, task, trigger
