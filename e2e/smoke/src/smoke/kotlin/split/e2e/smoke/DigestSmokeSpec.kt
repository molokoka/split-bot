package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

@CaptureLogs
class DigestSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }

        "the owner decides on the day's concepts" {
            val dm = environment.telegramDm(ALICE)
            environment.botDatabase().addCandidates(
                VocabularyCandidate("npm-ci", "npm ci", "Installs the lock file.", "npm ci in CI.", usage = 1),
                VocabularyCandidate("lock-file", "lock file", "Records exact versions.", "It pins zod.", usage = 3),
            )

            environment.letTheDailyJobsRun()
            dm.tap("alice", "Keep", onMessageShowing = "lock file")
            dm.tap("alice", "Know it", onMessageShowing = "npm ci")
            dm.tap("alice", "Skip", onMessageShowing = "npm ci")
            dm.say("alice", "/rank")

            dm.readable() shouldBe
                """
                #1 bot:
                     # lock file — kept
                     Records exact versions.
                     It pins zod.
                     [✓ Keep] [Skip] [Know it]
                #2 bot:
                     # npm ci — skipped
                     Installs the lock file.
                     npm ci in CI.
                     [Keep] [✓ Skip] [Know it]
                [alice] taps [Keep] on #1
                [alice] taps [Know it] on #2
                [alice] taps [Skip] on #2
                [alice] /rank
                #4 bot:
                     | Term      | Usage | Links | Known | Priority |
                     | lock file | 3     | 0     | 0%    | 3.00     |
                """.trimIndent()
        }
    })
