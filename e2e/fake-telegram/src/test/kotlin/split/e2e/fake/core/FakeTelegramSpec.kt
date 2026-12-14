package split.e2e.fake.core

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.shouldBe
import io.kotest.matchers.types.shouldBeInstanceOf
import io.kotest.property.Arb
import io.kotest.property.arbitrary.boolean
import io.kotest.property.arbitrary.int
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.long
import io.kotest.property.arbitrary.orNull
import io.kotest.property.arbitrary.pair
import io.kotest.property.arbitrary.triple
import io.kotest.property.checkAll
import kotlin.time.Duration.Companion.milliseconds

private const val GROUP = -100L
private val group = TgChat(GROUP, "group")
private val alice = TgUser(1, "Alice", "alice")
private val bobby = TgUser(2, "Bob", "bobby")
private val equal = listOf(listOf(Button("Equal", "eq")))

class FakeTelegramSpec :
    StringSpec({
        "a user's message is polled as a message update with snapshots of it and its reply target" {
            val telegram = FakeTelegram()
            val first = telegram.userSends(group, alice, "/split 90 dinner", replyToMessageId = null)
            val reply = telegram.userSends(group, bobby, "40", replyToMessageId = first.messageId)

            val update = telegram.poll(offset = null, timeoutSeconds = 0).last().shouldBeInstanceOf<MessageUpdate>()

            update.id shouldBe reply.updateId
            update.message.messageId shouldBe reply.messageId
            update.message.text shouldBe "40"
            update.message.from shouldBe bobby
            update.replyTo?.messageId shouldBe first.messageId
        }

        "a tap is polled as a callback update whose answer becomes an alert from the tapper" {
            val telegram = FakeTelegram()
            telegram.userSends(group, alice, "/split", replyToMessageId = null)
            val choice = telegram.send(GROUP, "Split how?", equal, isForceReply = false)
            telegram.userTaps(group, alice, choice.messageId, "eq")

            val tap = telegram.poll(offset = null, timeoutSeconds = 0).last().shouldBeInstanceOf<CallbackUpdate>()
            telegram.answerCallback(tap.callbackId, "Nope", showAlert = true)

            tap.message shouldBe choice
            tap.data shouldBe "eq"
            telegram.timeline(GROUP).last() shouldBe BotAlerted("alice", "Nope", showAlert = true)
        }

        "editing or deleting an unknown message reports it missing and records it unhandled" {
            val telegram = FakeTelegram()

            telegram.edit(GROUP, 9, "x", richMessage = null, keyboard = null, rawBody = "{\"e\":1}") shouldBe null
            telegram.delete(GROUP, 9, rawBody = "{\"d\":1}") shouldBe false

            telegram.unhandled() shouldBe
                listOf(
                    UnhandledCall("editMessageText", 400, "message not found", "{\"e\":1}"),
                    UnhandledCall("deleteMessage", 400, "message not found", "{\"d\":1}"),
                )
        }

        "the chat's first user is its only administrator" {
            val telegram = FakeTelegram()
            telegram.userSends(group, alice, "hi", replyToMessageId = null)
            telegram.userSends(group, bobby, "hi", replyToMessageId = null)

            telegram.administrators(GROUP) shouldBe listOf(alice)
        }

        "unhandled bot calls are kept by the core" {
            val telegram = FakeTelegram()
            telegram.unhandled().shouldBeEmpty()

            telegram.recordUnhandled(UnhandledCall("sendPhoto", 404, "method not handled", "{}"))

            telegram.unhandled().map { it.method } shouldBe listOf("sendPhoto")
        }

        "update ids keep increasing across resets" {
            val step = Arb.pair(Arb.int(0..3), Arb.boolean())
            checkAll(Arb.list(step, 1..20)) { steps ->
                val telegram = FakeTelegram()
                var lastUpdateId = 0L
                var highestOffset = 0L
                steps.forEach { (count, confirmAndReset) ->
                    repeat(count) {
                        val posted = telegram.userSends(group, alice, "hi", replyToMessageId = null)
                        (posted.updateId > lastUpdateId) shouldBe true
                        lastUpdateId = posted.updateId
                    }
                    val offset = if (confirmAndReset) lastUpdateId + 1 else null
                    if (offset != null) highestOffset = offset
                    telegram.poll(offset, timeoutSeconds = 0).forEach { (it.id >= highestOffset) shouldBe true }
                    if (confirmAndReset) {
                        telegram.reset() shouldBe true
                        telegram.timeline(GROUP).shouldBeEmpty()
                    }
                }
            }
        }

        "resets interleaved with polls keep confirmed updates gone, awaits honest and message ids increasing" {
            val step = Arb.triple(Arb.int(0..3), Arb.long(0L..15L).orNull(0.3), Arb.boolean())
            checkAll(Arb.list(step, 1..20)) { steps ->
                val telegram = FakeTelegram()
                val posted = mutableListOf<Long>()
                var highestOffset = 0L
                var lastMessageId = 0L
                steps.forEach { (count, offset, tryReset) ->
                    repeat(count) {
                        val user = telegram.userSends(group, alice, "hi", replyToMessageId = null)
                        val botMessage = telegram.send(GROUP, "ok", keyboard = null, isForceReply = false).messageId
                        user.messageId shouldBe lastMessageId + 1
                        botMessage shouldBe lastMessageId + 2
                        lastMessageId = botMessage
                        posted += user.updateId
                    }
                    if (offset != null) highestOffset = maxOf(highestOffset, offset)
                    telegram.poll(offset, timeoutSeconds = 0).forEach { (it.id >= highestOffset) shouldBe true }
                    posted.forEach { id ->
                        val confirmed = telegram.awaitConfirmed(id, 0.milliseconds) == AwaitOutcome.CONFIRMED
                        confirmed shouldBe (highestOffset > id)
                    }
                    if (tryReset && telegram.reset()) {
                        telegram.timeline(GROUP).shouldBeEmpty()
                        lastMessageId = 0L
                    }
                }
            }
        }

        "health follows polling and resets" {
            val telegram = FakeTelegram()
            telegram.health() shouldBe Health(botPolling = false)
            telegram.poll(offset = null, timeoutSeconds = 0)
            telegram.health() shouldBe Health(botPolling = true)

            telegram.resetHealth()

            telegram.health() shouldBe Health(botPolling = false)
        }
    })
