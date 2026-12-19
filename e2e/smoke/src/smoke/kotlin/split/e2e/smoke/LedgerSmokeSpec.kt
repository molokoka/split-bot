package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

private const val GROUP_ID = -100L

@CaptureLogs
class LedgerSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }
        val chat by lazy { environment.telegramChat(GROUP_ID) }

        "a group settles up" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split equal 90 dinner @bobby")
            chat.say("alice", "/balances")
            chat.say("alice", "/settle_suggest")
            chat.say("bobby", "/settle @alice 45")
            chat.say("alice", "/settlements")
            chat.say("alice", "/balance")
            chat.say("alice", "/history")

            chat.rendered() shouldBe
                """
                [alice] /split equal 90 dinner @bobby
                #2 bot: Expense added:

                     @alice paid 90.00 USD for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)
                [alice] /balances
                #4 bot: Balances:

                     @bobby owes @alice 45.00 USD
                [alice] /settle_suggest
                #6 bot: Suggested settlements:

                     @bobby to pay @alice 45.00 USD
                [bobby] /settle @alice 45
                #8 bot: Settlement recorded:

                     You paid 45.00 USD.
                [alice] /settlements
                #10 bot:
                     | Date       | From   | To     | Amount    |
                     | <date> | @bobby | @alice | 45.00 USD |
                [alice] /balance
                #12 bot: You're all settled up!
                [alice] /history
                #14 bot:
                     | Event                                       | Balances                     |
                     | <date> · dinner — @alice paid 90.00 USD | @bobby owes @alice 45.00 USD |
                     | <date> · @bobby paid @alice 45.00 USD   | Everyone's settled up in USD |
                """.trimIndent()
        }

        "expenses are listed and deleted by their payer or an admin" {
            chat.givenCast(ALICE, BOBBY)

            chat.say("alice", "/split equal 30 taxi @bobby")
            chat.say("bobby", "/split equal 20 lunch @alice")
            chat.say("alice", "/expenses")
            val taxi = chat.expenseIdOf("taxi")
            val lunch = chat.expenseIdOf("lunch")
            chat.say("bobby", "/delete $taxi")
            chat.say("alice", "/delete $taxi")
            chat.say("alice", "/delete zzzz")
            chat.say("alice", "/delete $lunch")
            chat.say("alice", "/expenses")

            chat.rendered() shouldBe
                """
                [alice] /split equal 30 taxi @bobby
                #2 bot: Expense added:

                     @alice paid 30.00 USD for <b>taxi</b>, split equally: @alice (15.00), @bobby (15.00)
                [bobby] /split equal 20 lunch @alice
                #4 bot: Expense added:

                     @bobby paid 20.00 USD for <b>lunch</b>, split equally: @bobby (10.00), @alice (10.00)
                [alice] /expenses
                #6 bot:
                     | Expense                    | Split            |
                     | taxi                       | equally:         |
                     | 30.00 USD · paid by @alice | @alice 15.00 USD |
                     | <id> · <date>      | @bobby 15.00 USD |
                     | lunch                      | equally:         |
                     | 20.00 USD · paid by @bobby | @alice 10.00 USD |
                     | <id> · <date>      | @bobby 10.00 USD |
                [bobby] /delete <id>
                #8 bot: Only the payer or a group admin can delete this expense.
                [alice] /delete <id>
                #10 bot: Expense deleted:

                     "taxi" (30.00 USD).
                [alice] /delete zzzz
                #12 bot: No active expense found matching "zzzz" — check /expenses.
                [alice] /delete <id>
                #14 bot: Expense deleted:

                     "lunch" (20.00 USD).
                [alice] /expenses
                #16 bot:
                     No expenses yet — use /split to log one.
                """.trimIndent()
        }
    })
