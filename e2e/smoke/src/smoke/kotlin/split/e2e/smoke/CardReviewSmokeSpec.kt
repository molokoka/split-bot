package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

@CaptureLogs
class CardReviewSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }

        "the owner reviews the card of the day" {
            environment.botDatabase().givenDueCard("lock file", "Records exact versions.")
            val dm = environment.telegramDm(ALICE)

            environment.letTheDailyJobsRun()
            dm.readable() shouldBe
                """
                #1 bot:
                     What is “lock file”?
                     (hidden: Records exact versions.)
                     [Again] [Good] [Easy]
                """.trimIndent()

            dm.tap("alice", "Good", onMessageShowing = "lock file")
            dm.say("alice", "/review")

            dm.readable() shouldBe
                """
                #1 bot:
                     What is “lock file”?
                     (hidden: Records exact versions.)
                     Good · next review <date>
                [alice] taps [Good] on #1
                [alice] /review
                #3 bot: Nothing to review today.
                """.trimIndent()
        }
    })
