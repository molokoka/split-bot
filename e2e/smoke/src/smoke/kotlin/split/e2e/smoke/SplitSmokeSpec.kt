package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldNotContain
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope

private const val GROUP_ID = -100L
private const val SPLITS_EACH = 10

@CaptureLogs
class SplitSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())
        val afterTestHooks = mutableListOf<suspend () -> Unit>()

        val environment by lazy { smoke.environment }
        val chat by lazy { environment.telegramChat(GROUP_ID) }
        val db by lazy { environment.botDatabase() }

        afterTest {
            coroutineScope { afterTestHooks.map { async { it() } }.awaitAll() }
            afterTestHooks.clear()
        }

        "equal split" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split 90 dinner @bobby")
            chat.tap("alice", "Equal")

            chat.rendered() shouldBe
                """
                [alice] /split 90 dinner @bobby
                #2 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)
                [alice] taps [Equal] on #2
                """.trimIndent()
            db.count("expense") shouldBe 1
        }

        "exact split" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split 90 dinner @bobby")
            chat.tap("alice", "Exact")
            chat.replyToPrompt("alice", "50")
            chat.replyToPrompt("alice", "40")
            chat.tap("alice", "Confirm")

            chat.rendered() shouldBe
                """
                [alice] /split 90 dinner @bobby
                #2 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
                [alice] taps [Exact] on #2
                #4 bot (force reply): How much is @alice's share? Reply to this message with an amount.
                [alice] ↳#4 50
                #7 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
                [alice] ↳#7 40
                #9 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
                [alice] taps [Confirm] on #9
                """.trimIndent()
        }

        "persistence across bot restart" {
            chat.givenCast(ALICE, BOBBY)
            chat.say("alice", "/split 90 dinner @bobby")
            chat.tap("alice", "Equal")

            environment.restartBot()
            chat.say("alice", "/balance")

            chat.rendered() shouldBe
                """
                [alice] /split 90 dinner @bobby
                #2 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)
                [alice] taps [Equal] on #2
                [alice] /balance
                #4 bot: Balances:

                     @bobby owes you 45.00 USD
                """.trimIndent()
        }

        "concurrent splits keep every expense" {
            chat.givenCast(ALICE, BOBBY)
            val splits =
                (1..SPLITS_EACH).flatMap { k ->
                    listOf("alice" to "/split 10 item$k @bobby", "bobby" to "/split 10 item$k @alice")
                }

            chat.sayAll(splits)
            val prompts = chat.messagesShowing("Equal")
            // Only a split's author may choose its mode, so alice's taps settle exactly her drafts.
            prompts.forEach { chat.tap("alice", "Equal", onMessage = it) }
            chat.messagesShowing("Equal").forEach { chat.tap("bobby", "Equal", onMessage = it) }

            chat.messagesShowing("Equal") shouldBe emptyList()
            val payers = prompts.map { chat.payerOn(it) }
            payers.groupingBy { it }.eachCount() shouldBe mapOf("alice" to SPLITS_EACH, "bobby" to SPLITS_EACH)
            chat.say("alice", "/balance")

            db.count("expense") shouldBe splits.size.toLong()
            val balance = chat.lastBotMessage()
            balance shouldBe "You're all settled up!"
            balance shouldNotContain "owes"
        }
    })
