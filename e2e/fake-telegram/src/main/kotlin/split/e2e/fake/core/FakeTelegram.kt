package split.e2e.fake.core

import kotlinx.serialization.json.JsonElement
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

private class Tap(
    val chatId: Long,
    val actor: String,
)

@Suppress("TooManyFunctions")
class FakeTelegram(
    private val awaitTimeout: Duration = 15.seconds,
) : BotSide,
    ControlSide {
    private val chats = ChatLog()
    private val updates = UpdateQueue<Update>()
    private val lock = Any()
    private val taps = mutableMapOf<String, Tap>()
    private val unhandledCalls = mutableListOf<UnhandledCall>()

    override suspend fun poll(
        offset: Long?,
        timeoutSeconds: Int,
    ): List<Update> = updates.poll(offset, timeoutSeconds)

    override fun send(
        chatId: Long,
        text: String?,
        keyboard: List<List<Button>>?,
        isForceReply: Boolean,
    ): MessageSnapshot = chats.botSent(chatId, text, null, keyboard, isForceReply)

    override fun sendRich(
        chatId: Long,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
    ): MessageSnapshot = chats.botSent(chatId, null, richMessage, keyboard, isForceReply = false)

    override fun edit(
        chatId: Long,
        messageId: Long,
        text: String?,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
        rawBody: String,
    ): MessageSnapshot? =
        chats.botEdited(chatId, messageId, text, richMessage, keyboard).also { edited ->
            if (edited == null) recordMissingMessage("editMessageText", rawBody)
        }

    override fun delete(
        chatId: Long,
        messageId: Long,
        rawBody: String,
    ): Boolean =
        chats.botDeleted(chatId, messageId).also { deleted ->
            if (!deleted) recordMissingMessage("deleteMessage", rawBody)
        }

    override fun answerCallback(
        callbackId: String?,
        text: String?,
        showAlert: Boolean,
    ) {
        val tap = synchronized(lock) { taps[callbackId] }
        if (text != null && tap != null) chats.botAlerted(tap.chatId, tap.actor, text, showAlert)
    }

    override fun administrators(chatId: Long): List<TgUser> = listOfNotNull(chats.firstUser(chatId))

    override fun recordUnhandled(call: UnhandledCall) {
        synchronized(lock) { unhandledCalls += call }
    }

    private fun recordMissingMessage(
        method: String,
        rawBody: String,
    ) = recordUnhandled(UnhandledCall(method, BAD_REQUEST, "message not found", rawBody))

    override fun userSends(
        chat: TgChat,
        from: TgUser,
        text: String,
        replyToMessageId: Long?,
    ): PostedUpdate {
        val message = chats.userSent(chat, from, text, replyToMessageId)
        val replyTo = replyToMessageId?.let { chats.message(chat.id, it) }
        val updateId = updates.enqueue { id -> MessageUpdate(id, epochSeconds(), message, replyTo) }
        return PostedUpdate(updateId, message.messageId)
    }

    override fun userTaps(
        chat: TgChat,
        from: TgUser,
        messageId: Long,
        data: String,
    ): PostedUpdate {
        val message = chats.userTapped(chat, from, messageId, data)
        // answerCallback takes the same lock, so a bot answering right after its poll waits for this registration.
        val updateId =
            synchronized(lock) {
                updates
                    .enqueue { id -> CallbackUpdate(id, epochSeconds(), "cbq-$id", from, message, data) }
                    .also { taps["cbq-$it"] = Tap(chat.id, actorOf(from)) }
            }
        return PostedUpdate(updateId)
    }

    override fun botMembershipChanged(
        chat: TgChat,
        from: TgUser,
        oldStatus: String,
        newStatus: String,
    ): PostedUpdate {
        chats.botMembershipChanged(chat, from, oldStatus, newStatus)
        val updateId =
            updates.enqueue { id -> MyChatMemberUpdate(id, epochSeconds(), chat, from, oldStatus, newStatus) }
        return PostedUpdate(updateId)
    }

    override fun timeline(chatId: Long): List<ChatEvent> = chats.timeline(chatId)

    override suspend fun awaitConfirmed(
        updateId: Long,
        timeout: Duration?,
    ): AwaitOutcome = updates.awaitConfirmed(updateId, timeout ?: awaitTimeout)

    override fun health(): Health = Health(botPolling = updates.hasBeenPolled())

    override fun resetHealth() = updates.resetPolled()

    override fun unhandled(): List<UnhandledCall> = synchronized(lock) { unhandledCalls.toList() }

    override fun reset(): Boolean =
        synchronized(lock) {
            if (!updates.allConfirmed()) return false
            chats.clear()
            taps.clear()
            unhandledCalls.clear()
            true
        }
}

internal fun epochSeconds(): Long = System.currentTimeMillis() / MILLIS_PER_SECOND

private const val MILLIS_PER_SECOND = 1000
private const val BAD_REQUEST = 400
