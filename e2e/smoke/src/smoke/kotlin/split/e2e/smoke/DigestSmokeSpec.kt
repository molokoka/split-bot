package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

private const val GROUP_ID = -100L
private const val LOCK_FILE_MESSAGE = 1L
private const val NPM_CI_MESSAGE = 2L

@CaptureLogs
class DigestSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }

        "the owner decides on the day's concepts" {
            val dm = environment.telegramDm(ALICE)
            val group = environment.telegramChat(GROUP_ID).apply { cast(ALICE) }
            environment.botDatabase().addCandidates(
                VocabularyCandidate("npm-ci", "npm ci", "Installs the lock file.", "npm ci in CI.", usage = 1),
                VocabularyCandidate("lock-file", "lock file", "Records exact versions.", "It pins zod.", usage = 3),
            )

            group.say("alice", "good morning")
            dm.tap("alice", "Keep", onMessage = LOCK_FILE_MESSAGE)
            dm.tap("alice", "Know it", onMessage = NPM_CI_MESSAGE)
            dm.tap("alice", "Skip", onMessage = NPM_CI_MESSAGE)
            dm.say("alice", "/rank")

            dm.rendered() shouldBe
                """
                #1 bot:
                     <h3>lock file — kept</h3>
                     <p>Records exact versions.</p>
                     <p><i>It pins zod.</i></p>
                     [✓ Keep] [Skip] [Know it]
                #2 bot:
                     <h3>npm ci — skipped</h3>
                     <p>Installs the lock file.</p>
                     <p><i>npm ci in CI.</i></p>
                     [Keep] [✓ Skip] [Know it]
                [alice] taps [Keep] on #1
                [alice] taps [Know it] on #2
                [alice] taps [Skip] on #2
                [alice] /rank
                #4 bot:
                     <table bordered striped><tr><th>Term</th><th>Usage</th><th>Links</th><th>Known</th><th>Priority</th></tr>
                     <tr><td>lock file</td><td align="right">3</td><td align="right">0</td><td align="right">0%</td><td align="right">3.00</td></tr></table>
                """.trimIndent()
        }
    })
