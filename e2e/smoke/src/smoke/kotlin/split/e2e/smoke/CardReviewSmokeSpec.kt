package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

private const val GROUP_ID = -100L
private const val CARD_MESSAGE = 1L

@CaptureLogs
class CardReviewSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }

        "the owner reviews the card of the day" {
            environment.botDatabase().givenDueCard("lock file", "Records exact versions.")
            val dm = environment.telegramDm(ALICE)
            val group = environment.telegramChat(GROUP_ID).apply { cast(ALICE) }

            group.say("alice", "good morning")
            dm.rendered() shouldBe
                """
                #1 bot:
                     <p><b>What is “lock file”?</b></p>
                     <p><tg-spoiler>Records exact versions.</tg-spoiler></p>
                     [Again] [Good] [Easy]
                """.trimIndent()

            dm.tap("alice", "Good", onMessage = CARD_MESSAGE)
            dm.say("alice", "/review")

            dm.rendered() shouldBe
                """
                #1 bot:
                     <p><b>What is “lock file”?</b></p>
                     <p><tg-spoiler>Records exact versions.</tg-spoiler></p>
                     <p>Good · next review <date></p>
                [alice] taps [Good] on #1
                [alice] /review
                #3 bot: Nothing to review today.
                """.trimIndent()
        }
    })
