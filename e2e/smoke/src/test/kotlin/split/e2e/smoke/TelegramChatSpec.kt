package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.ktor.http.HttpStatusCode

private const val GROUP = -100L
private val group = TgChat(GROUP, "group")

private fun keyboard(vararg buttons: Pair<String, String>): List<List<Button>> =
    listOf(buttons.map { (label, data) -> Button(label, data) })

private fun draft(
    payer: String,
    other: String,
) = "Expense added:\n\n@$payer paid 10.00 USD for <b>item1</b>, split equally: @$payer (5.00), @$other (5.00)"

private fun chatOver(control: FakeControl): TelegramChat {
    val chat = TelegramChat(control.client, GROUP)
    chat.cast(ALICE, BOBBY)
    return chat
}

private const val NO_EXPENSES = "No expenses yet — use /split to log one."

private fun expensesTable(vararg rows: Pair<String, String>): RichMessage =
    RichMessage(
        listOf(
            RichTable(
                listOf(listOf(RichTableCell("Expense"), RichTableCell("Split"))) +
                    rows.map { (description, id) ->
                        listOf(
                            RichTableCell("$description\n30.00 USD · paid by @alice\n$id · 2026-12-15"),
                            RichTableCell("equally:\n@alice 15.00 USD\n@bobby 15.00 USD"),
                        )
                    },
                caption = "Last 10 expenses:",
            ),
        ),
    )

class TelegramChatSpec :
    StringSpec({
        "botAddedBy posts a my_chat_member update from the actor" {
            val control = FakeControl()

            chatOver(control).botAddedBy("alice")

            control.posted shouldBe
                listOf(PostMyChatMember(group, ALICE.user, oldStatus = "left", newStatus = "member"))
            control.awaited shouldBe listOf(100L)
        }

        "a DM chat posts to the persona's private chat" {
            val control = FakeControl(timeline = listOf(UserSent("alice", 1, "hi")))
            val dm = TelegramChat.dm(control.client, ALICE)

            dm.say("alice", "hi")
            dm.rendered() shouldBe "[alice] hi"

            control.posted shouldBe listOf(PostMessage(TgChat(1, "private"), ALICE.user, "hi"))
            control.paths.last() shouldBe "GET /control/chats/1"
        }

        "a tap finds the message by its heading, not by what else it mentions" {
            val buttons = keyboard("Keep" to "keep")
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(1, richMessage = RichMessage(html = "<h3>lock file</h3>"), keyboard = buttons),
                            BotSent(
                                2,
                                richMessage = RichMessage(html = "<h3>npm ci</h3>\n<p>Installs the lock file.</p>"),
                                keyboard = buttons,
                            ),
                        ),
                )
            val chat = chatOver(control)

            chat.tap("alice", "Keep", onMessageShowing = "lock file")

            control.posted shouldBe listOf(PostCallbackQuery(group, ALICE.user, 1, "keep"))
            val failure = shouldThrow<AssertionError> { chat.tap("alice", "Keep", onMessageShowing = "zod") }
            failure.message shouldContain "zod"
        }

        "a group chat stays the default" {
            val control = FakeControl()

            TelegramChat(control.client, GROUP).apply { cast(ALICE) }.say("alice", "/help")

            control.posted shouldBe listOf(PostMessage(group, ALICE.user, "/help"))
        }

        "an expense id is read from the newest expenses table" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, richMessage = expensesTable("taxi" to "00000000")),
                            BotSent(4, richMessage = expensesTable("taxi" to "3f2a9c1b", "lunch" to "a1b2c3d4")),
                            BotSent(5, text = "Expense deleted"),
                        ),
                )

            val chat = chatOver(control)

            chat.expenseIdOf("taxi") shouldBe "3f2a9c1b"
            chat.expenseIdOf("lunch") shouldBe "a1b2c3d4"
        }

        "a missing or repeated expense fails with the chat printed" {
            val tables =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, richMessage = expensesTable("lunch" to "a1b2c3d4")),
                            BotSent(4, richMessage = expensesTable("taxi" to "3f2a9c1b", "taxi" to "0badc0de")),
                        ),
                )
            val noTable = FakeControl(timeline = listOf(BotSent(2, text = "No expenses yet")))
            val emptiedSince =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, richMessage = expensesTable("taxi" to "3f2a9c1b")),
                            BotSent(4, text = "Expense deleted"),
                            BotSent(6, richMessage = RichMessage(listOf(RichParagraph(NO_EXPENSES)))),
                        ),
                )

            val repeated = shouldThrow<AssertionError> { chatOver(tables).expenseIdOf("taxi") }
            val missing = shouldThrow<AssertionError> { chatOver(tables).expenseIdOf("lunch") }
            val partial = shouldThrow<AssertionError> { chatOver(tables).expenseIdOf("tax") }
            val none = shouldThrow<AssertionError> { chatOver(noTable).expenseIdOf("taxi") }
            val deleted = shouldThrow<AssertionError> { chatOver(emptiedSince).expenseIdOf("taxi") }

            repeated.message shouldContain "2 expenses \"taxi\" in the newest /expenses"
            repeated.message shouldContain "#4 bot:"
            missing.message shouldContain "No expense \"lunch\" in the newest /expenses"
            partial.message shouldContain "No expense \"tax\" in the newest /expenses"
            none.message shouldContain "No expense \"taxi\" in the newest /expenses"
            none.message shouldContain "#2 bot: No expenses yet"
            deleted.message shouldContain "No expense \"taxi\" in the newest /expenses"
            deleted.message shouldContain "#6 bot:"
        }

        "a tap on a unique label sends a callback for that message and awaits it" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            UserSent("alice", 1, "/split 90 dinner @bobby"),
                            BotSent(2, text = "Split how?", keyboard = keyboard("Equal" to "eq", "Exact" to "ex")),
                        ),
                )

            chatOver(control).tap("alice", "Exact")

            control.posted shouldBe listOf(PostCallbackQuery(group, ALICE.user, 2, "ex"))
            control.awaited shouldBe listOf(100L)
        }

        "a tap on a label nowhere in the chat fails, printing the chat" {
            val control =
                FakeControl(timeline = listOf(BotSent(2, text = "Split how?", keyboard = keyboard("Equal" to "eq"))))

            val error = shouldThrow<AssertionError> { chatOver(control).tap("alice", "Exact") }

            error.message shouldContain "No button labelled \"Exact\""
            error.message shouldContain "#2 bot: Split how?\n     [Equal]"
            control.posted shouldBe emptyList()
        }

        "an ambiguous label fails naming both messages" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, text = "lunch", keyboard = keyboard("Cancel" to "c1")),
                            BotSent(6, text = "dinner", keyboard = keyboard("Cancel" to "c2")),
                        ),
                )

            val error = shouldThrow<AssertionError> { chatOver(control).tap("alice", "Cancel") }

            error.message shouldContain "\"Cancel\" appears on messages [#2, #6]"
            error.message shouldContain "#6 bot: dinner"
            control.posted shouldBe emptyList()
        }

        "an ambiguous label is tapped on the message named by onMessage" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, text = "lunch", keyboard = keyboard("Cancel" to "c1")),
                            BotSent(6, text = "dinner", keyboard = keyboard("Cancel" to "c2")),
                        ),
                )

            chatOver(control).tap("alice", "Cancel", onMessage = 6)

            control.posted shouldBe listOf(PostCallbackQuery(group, ALICE.user, 6, "c2"))
        }

        "a reply goes to the newest visible force-reply prompt, then awaits" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(3, text = "alice's share?", isForceReply = true),
                            BotSent(5, text = "bobby's share?", isForceReply = true),
                        ),
                )

            chatOver(control).replyToPrompt("bobby", "40")

            control.posted shouldBe listOf(PostMessage(group, BOBBY.user, "40", replyToMessageId = 5))
            control.awaited shouldBe listOf(100L)
        }

        "a reply with no prompt in the chat fails, printing the chat" {
            val control = FakeControl(timeline = listOf(BotSent(2, text = "Expense added")))

            val error = shouldThrow<AssertionError> { chatOver(control).replyToPrompt("alice", "50") }

            error.message shouldContain "There is no prompt to reply to"
            error.message shouldContain "#2 bot: Expense added"
        }

        "saying something posts it to the group and awaits it" {
            val control = FakeControl()

            chatOver(control).say("alice", "/balance")

            control.posted shouldBe listOf(PostMessage(group, ALICE.user, "/balance"))
            control.awaited shouldBe listOf(100L)
        }

        "sayAll awaits only the highest update id" {
            val control = FakeControl()

            chatOver(control).sayAll(listOf("alice" to "/split 10 item1 @bobby", "bobby" to "/split 10 item1 @alice"))

            control.posted shouldBe
                listOf(
                    PostMessage(group, ALICE.user, "/split 10 item1 @bobby"),
                    PostMessage(group, BOBBY.user, "/split 10 item1 @alice"),
                )
            control.awaited shouldBe listOf(101L)
        }

        "messages showing a label are listed in message order" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(5, text = "How should this be split?", keyboard = keyboard("Equal" to "eq")),
                            BotSent(3, text = "How should this be split?", keyboard = keyboard("Equal" to "eq")),
                            BotSent(4, text = "Balances: none"),
                            BotEdited(3, text = "Expense added"),
                        ),
                )

            chatOver(control).messagesShowing("Equal") shouldBe listOf(5L)
        }

        "the payer on a message is the one its expense names" {
            val control = FakeControl(timeline = listOf(BotSent(3, text = draft("bobby", "alice"))))

            chatOver(control).payerOn(3) shouldBe "bobby"
        }

        "a message that names no payer fails, printing the chat" {
            val control = FakeControl(timeline = listOf(BotSent(3, text = "How should this be split?")))

            val error = shouldThrow<AssertionError> { chatOver(control).payerOn(3) }

            error.message shouldContain "Message #3 names no payer"
            error.message shouldContain "#3 bot: How should this be split?"
        }

        "the last bot message is the newest message the bot shows" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            BotSent(2, text = "Expense added"),
                            UserSent("alice", 3, "/balance"),
                            BotSent(4, text = "You're all settled up!"),
                            BotEdited(2, text = "Expense edited"),
                        ),
                )

            chatOver(control).lastBotMessage() shouldBe "You're all settled up!"
        }

        "an update the bot never finishes fails, printing the chat" {
            val control =
                FakeControl(
                    timeline = listOf(UserSent("alice", 1, "/balance")),
                    awaitStatus = HttpStatusCode.RequestTimeout,
                )

            val error = shouldThrow<AssertionError> { chatOver(control).say("alice", "/balance") }

            error.message shouldContain "did not finish update 100"
            error.message shouldContain "[alice] /balance"
        }

        "the cast introduces itself with a DM /start each, before the scenario" {
            val control = FakeControl()

            TelegramChat(control.client, GROUP).givenCast(ALICE, BOBBY)

            control.posted shouldBe
                listOf(
                    PostMessage(TgChat(1, "private"), ALICE.user, "/start"),
                    PostMessage(TgChat(2, "private"), BOBBY.user, "/start"),
                )
            control.awaited shouldBe listOf(100L, 101L)
        }

        "the rendered chat reads like SplitFlowSpec" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            UserSent("alice", 1, "/split 90 dinner @bobby"),
                            BotSent(2, text = "Split how?", keyboard = keyboard("Equal" to "eq")),
                            UserTapped("alice", 2, "Equal", "eq"),
                            BotEdited(2, text = "Expense added:\n\n@alice paid 90.00 USD"),
                            BotSent(3, text = "gone"),
                            BotDeleted(3),
                            BotSent(
                                4,
                                richMessage =
                                    RichMessage(
                                        listOf(
                                            RichTable(
                                                listOf(
                                                    listOf(RichTableCell("Person"), RichTableCell("Amount")),
                                                    listOf(RichTableCell("@alice"), RichTableCell("—")),
                                                ),
                                            ),
                                        ),
                                    ),
                            ),
                            BotAlerted("bobby", "Not yours"),
                        ),
                )

            chatOver(control).rendered() shouldBe
                """
                [alice] /split 90 dinner @bobby
                #2 bot: Expense added:

                     @alice paid 90.00 USD
                [alice] taps [Equal] on #2
                #4 bot:
                     | Person | Amount |
                     | @alice | —      |
                (alert to bobby: "Not yours")
                """.trimIndent()
        }
    })
