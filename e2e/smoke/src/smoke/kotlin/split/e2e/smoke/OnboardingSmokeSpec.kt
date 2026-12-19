package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

private const val GROUP_ID = -100L
private const val BULLET = "     • "

// /members lists in database order, which follows the members' random UUIDs.
private fun String.withSortedBullets(): String {
    val lines = lines()
    val bullets = lines.filter { it.startsWith(BULLET) }.sorted().iterator()
    return lines.joinToString("\n") { if (it.startsWith(BULLET)) bullets.next() else it }
}

@CaptureLogs
class OnboardingSmokeSpec :
    StringSpec({
        val smoke = extension(SmokeTestExtension())

        val environment by lazy { smoke.environment }

        "a new group is welcomed and shows its commands" {
            val chat = environment.telegramChat(GROUP_ID).apply { cast(ALICE) }

            chat.botAddedBy("alice")
            chat.tap("alice", "📋 Commands")
            chat.tap("alice", "⚙️ Advanced")
            chat.tap("alice", "💰 Balance")
            chat.tap("alice", "🤝 Settle")
            chat.tap("alice", "🧾 Split")
            chat.say("alice", "/help")

            chat.rendered() shouldBe
                """
                [alice] adds the bot
                #1 bot: 👋 Hi! I split expenses for this group.

                     One thing first: everyone who'll be <code>@mentioned</code> in /split needs to send me /start — type /start here to register yourself.

                     This group's default currency is USD — change it anytime with /currency.

                     Tap below to see everything I can do.
                     [📋 Commands]
                [alice] taps [📋 Commands] on #1
                #2 bot: 🎯 Essential
                     /split — log an expense (tap 🧾 Split below, or just run /split and I'll walk you through it)
                     /balance — see who owes you and who you owe
                     /settle <code>@person</code> <code>amount</code> — record that you paid them (or tap 🤝 Settle below)
                     /members — list who I recognize in this group
                     /commands — this message

                     To mention someone in <code>/split</code> or <code>/settle</code>, they need to have sent me /start at least once.
                     [🧾 Split] [💰 Balance] [🤝 Settle]
                     [⚙️ Advanced]
                [alice] taps [⚙️ Advanced] on #2
                #3 bot: ⚙️ Advanced
                     One-line /split — skip the guided prompts and enter everything at once:
                     <code>/split 90 dinner @alice @bob</code> — pick Equal or Exact after
                     <code>/split equal 90 dinner @alice @bob</code> — split equally, no tap needed
                     <code>/split exact 90 dinner @alice 50 @bob 40</code> — exact amounts, right in the command
                     <code>/split exact 90 dinner @alice @bob</code> — exact split, enter amounts by replying
                     (currency defaults to the group's if omitted)

                     /balances — see every member's balance
                     /expenses — last 10 expenses
                     /expenses pending — splits still waiting on someone's amount
                     /delete <code>id</code> — remove an expense (payer or admin only)
                     /settle_suggest — minimal set of payments to settle the group up
                     /settlements — last 10 recorded settlements
                     /history — each member's balance after the last 20 splits and settlements
                     /currency <code>currency</code> — set this group's default currency
                [alice] taps [💰 Balance] on #2
                #4 bot: You're all settled up!
                [alice] taps [🤝 Settle] on #2
                #5 bot: Usage: /settle <code>@person</code> <code>amount</code>
                [alice] taps [🧾 Split] on #2
                #6 bot (force reply): What's this expense for? Reply with a short description, e.g. "dinner".
                [alice] /help
                #8 bot: 🎯 Essential
                     /split — log an expense you paid. A few ways to use it:
                     <code>/split 90 dinner @alice @bob</code> — pick Equal or Exact after
                     <code>/split equal 90 dinner @alice @bob</code> — split equally, no tap needed
                     <code>/split exact 90 dinner @alice 50 @bob 40</code> — exact amounts, right in the command
                     <code>/split exact 90 dinner @alice @bob</code> — exact split, enter amounts by replying
                     <code>/split</code> or <code>/split dinner</code> — leave anything out and I'll ask for it
                     (currency defaults to the group's if omitted)
                     /balance — see who owes you and who you owe
                     /members — list who I recognize in this group
                     /help — this message

                     ⚙️ Advanced
                     /balances — see every member's balance
                     /expenses — last 10 expenses
                     /expenses pending — splits still waiting on someone's amount
                     /delete <code>id</code> — remove an expense (payer or admin only)
                     /settle <code>@person</code> <code>amount</code> — record that you paid them
                     /settle_suggest — minimal set of payments to settle the group up
                     /settlements — last 10 recorded settlements
                     /history — each member's balance after the last 20 splits and settlements
                     /currency <code>currency</code> — set this group's default currency

                     To mention someone in <code>/split</code> or <code>/settle</code>, they need to have sent me /start at least once.
                """.trimIndent()
        }

        "members register in a DM and in the group" {
            val dm = environment.telegramDm(ALICE)
            val chat = environment.telegramChat(GROUP_ID).apply { cast(ALICE, BOBBY) }

            dm.say("alice", "/start")
            dm.say("alice", "hi")
            chat.say("alice", "/start")
            chat.say("bobby", "/start")
            chat.say("alice", "/members")
            chat.say("bobby", "/nosuch")
            chat.say("bobby", "see you all at dinner")

            dm.rendered() shouldBe
                """
                [alice] /start
                #2 bot: 👋 Hi! I split expenses for groups of friends, right inside Telegram.

                     I only work inside a group chat — I can't track anything here in a DM.

                     To get started:
                     1. Tap the button below and pick a group
                     2. Once I'm in, everyone who wants to be <code>@mentioned</code> in /split should also send me /start — same as you just did here
                     3. Then just /split an expense and I'll take it from there
                     [➕ Add me to a group]
                [alice] hi
                #4 bot: I only work inside group chats — add me to one first.
                     [➕ Add me to a group]
                """.trimIndent()
            chat.rendered().withSortedBullets() shouldBe
                """
                [alice] /start
                #2 bot: ✅ You're registered, @alice. Nobody else in the group has registered yet — ask everyone to run /start too.
                [bobby] /start
                #4 bot: ✅ You're registered, @bobby — I'll recognize you when you're <code>@mentioned</code> in /split.

                     Here's who's registered already: @alice, @bobby
                     — /members to check out members.
                [alice] /members
                #6 bot: Members:

                     • @alice (Alice)
                     • @bobby (Bob)
                [bobby] /nosuch
                [bobby] see you all at dinner
                """.trimIndent()
        }
    })
