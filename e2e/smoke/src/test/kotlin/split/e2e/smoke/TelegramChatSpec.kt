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

class TelegramChatSpec :
    StringSpec({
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

        "prompts answering a command pair with the commands' authors in order" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            UserSent("alice", 1, "/split 10 item1 @bobby"),
                            UserSent("bobby", 2, "/split 10 item1 @alice"),
                            BotSent(3, text = "How should this be split?", keyboard = keyboard("Equal" to "eq")),
                            UserSent("alice", 4, "/balance"),
                            BotSent(5, text = "How should this be split?", keyboard = keyboard("Equal" to "eq")),
                            BotSent(6, text = "Balances: none"),
                        ),
                )

            chatOver(control).promptsAnswering("/split", "Equal") shouldBe listOf("alice" to 3L, "bobby" to 5L)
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

        "prompts that don't match their commands one to one fail, printing the chat" {
            val control =
                FakeControl(
                    timeline =
                        listOf(
                            UserSent("alice", 1, "/split 10 item1 @bobby"),
                            UserSent("bobby", 2, "/split 10 item1 @alice"),
                            BotSent(3, text = "How should this be split?", keyboard = keyboard("Equal" to "eq")),
                        ),
                )

            val error = shouldThrow<AssertionError> { chatOver(control).promptsAnswering("/split", "Equal") }

            error.message shouldContain "2 \"/split\" messages but 1 showing [Equal]"
            error.message shouldContain "[bobby] /split 10 item1 @alice"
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
