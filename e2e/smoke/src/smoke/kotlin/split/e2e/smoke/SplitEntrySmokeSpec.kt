package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

private const val GROUP_ID = -100L
private const val ONE_LINE_EXPENSES = 3L

@CaptureLogs
class SplitEntrySmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }
        val chat by lazy { environment.telegramChat(GROUP_ID) }
        val db by lazy { environment.botDatabase() }

        "one-line splits, currency and their errors" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split equal 30 taxi @bobby")
            chat.say("alice", "/split exact 90 dinner @bobby 40")
            chat.say("alice", "/split 10 lunch @carol")
            chat.say("alice", "/split exact 10 snack @bobby 20")
            chat.say("alice", "/split equal 10 x @bobby 5")
            chat.say("alice", "/currency eur")
            chat.say("alice", "/split equal 20 tram @bobby")
            chat.say("alice", "/currency euro")
            chat.say("alice", "/balance")

            chat.rendered() shouldBe
                """
                [alice] /split equal 30 taxi @bobby
                #2 bot: Expense added:

                     @alice paid 30.00 USD for <b>taxi</b>, split equally: @alice (15.00), @bobby (15.00)
                [alice] /split exact 90 dinner @bobby 40
                #4 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
                [alice] /split 10 lunch @carol
                #6 bot: I don't recognize <code>@carol</code> yet — ask them to run /start with me first.
                [alice] /split exact 10 snack @bobby 20
                #8 bot: The amounts given (20.00 USD) add up to more than the total (10.00 USD).
                [alice] /split equal 10 x @bobby 5
                #10 bot: You said <code>equal</code> but gave specific amounts — did you mean <code>exact</code>?
                [alice] /currency eur
                #12 bot: Currency updated:

                     This group's default currency is now EUR — new expenses use EUR unless you set a different currency inline, e.g. <code>/split 90 USD dinner @bob</code>.
                [alice] /split equal 20 tram @bobby
                #14 bot: Expense added:

                     @alice paid 20.00 EUR for <b>tram</b>, split equally: @alice (10.00), @bobby (10.00)
                [alice] /currency euro
                #16 bot: Usage: /currency <code>currency</code>, e.g. /currency EUR
                [alice] /balance
                #18 bot: Balances:

                     @bobby owes you 10.00 EUR
                     @bobby owes you 55.00 USD
                """.trimIndent()
            db.count("expense") shouldBe ONE_LINE_EXPENSES
        }

        "a bare split asks for what's missing" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split")
            chat.replyToPrompt("alice", "dinner")
            chat.replyToPrompt("alice", "lots")
            chat.replyToPrompt("alice", "90 EUR")
            chat.replyToPrompt("alice", "@bobby")
            chat.tap("alice", "Equal")

            chat.rendered() shouldBe
                """
                [alice] /split
                #2 bot (force reply): What's this expense for? Reply with a short description, e.g. "dinner".
                [alice] ↳#2 dinner
                #4 bot (force reply): How much, and in what currency? Reply with an amount, e.g. 90 or 90 EUR (defaults to USD).
                [alice] ↳#4 lots
                #6 bot: That doesn't look like an amount — reply with a positive number with at most 2 decimal places, optionally followed by a currency, e.g. 42.50 or 42.50 EUR.
                [alice] ↳#4 90 EUR
                #8 bot (force reply): Who split this with you? Reply with their usernames, e.g. <code>@alice @bob</code> — they'll need to send me /start first so I recognize them.
                [alice] ↳#8 @bobby
                #10 bot: Expense added:

                     @alice paid 90.00 EUR for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)
                [alice] taps [Equal] on #10
                """.trimIndent()
            db.count("expense") shouldBe 1
        }

        "an exact split can be guarded, resumed from the pending list and cancelled" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split exact 90 dinner @bobby")
            chat.tap("bobby", "Cancel")
            chat.say("alice", "/expenses pending")
            chat.tap("bobby", "Enter your amount — dinner")
            chat.replyToPrompt("bobby", "40")
            chat.tap("alice", "Cancel")
            chat.say("alice", "/expenses pending")

            chat.rendered() shouldBe
                """
                [alice] /split exact 90 dinner @bobby
                #2 bot: Split cancelled.
                #4 bot (force reply): How much is @alice's share? Reply to this message with an amount.
                [bobby] taps [Cancel] on #3
                (alert to bobby: "Only the person who started this split can do that.")
                [alice] /expenses pending
                #6 bot:
                     | Split     | Status   |
                     | dinner    | @alice — |
                     | 90.00 USD | @bobby — |
                     [Enter your amount — dinner]
                [bobby] taps [Enter your amount — dinner] on #6
                #7 bot: @alice, someone else is entering their amount now — tap "Enter your amount" again when you're ready.
                #8 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
                [bobby] ↳#8 40
                #10 bot: Split cancelled.
                [alice] taps [Cancel] on #10
                [alice] /expenses pending
                #12 bot:
                     No pending splits.
                """.trimIndent()
            db.count("expense") shouldBe 0
        }
    })
