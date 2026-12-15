package split.e2e.fake.core

import kotlinx.serialization.json.JsonElement

private class Chat(
    val chat: TgChat,
) {
    var lastMessageId = 0L
    val events = mutableListOf<ChatEvent>()
    val messages = mutableMapOf<Long, MessageSnapshot>()
    var firstUser: TgUser? = null
}

@Suppress("TooManyFunctions")
class ChatLog {
    private val lock = Any()
    private val chats = mutableMapOf<Long, Chat>()

    fun userSent(
        chat: TgChat,
        from: TgUser,
        text: String,
        replyToMessageId: Long?,
    ): MessageSnapshot =
        synchronized(lock) {
            val state = chats.getOrPut(chat.id) { Chat(chat) }
            if (state.firstUser == null) state.firstUser = from
            val messageId = ++state.lastMessageId
            val message = MessageSnapshot(chat, messageId, from, text, null, null)
            state.messages[messageId] = message
            state.events += UserSent(actorOf(from), messageId, text, replyToMessageId)
            message
        }

    fun botMembershipChanged(
        chat: TgChat,
        from: TgUser,
        oldStatus: String,
        newStatus: String,
    ) = synchronized(lock) {
        chats.getOrPut(chat.id) { Chat(chat) }.events += BotMembershipChanged(actorOf(from), oldStatus, newStatus)
    }

    fun userTapped(
        chat: TgChat,
        from: TgUser,
        messageId: Long,
        callbackData: String,
    ): MessageSnapshot? =
        synchronized(lock) {
            val state = chats.getOrPut(chat.id) { Chat(chat) }
            val message = state.messages[messageId]
            val label =
                message
                    ?.keyboard
                    ?.flatten()
                    ?.firstOrNull { it.callbackData == callbackData }
                    ?.text ?: callbackData
            state.events += UserTapped(actorOf(from), messageId, label, callbackData)
            message
        }

    fun botSent(
        chatId: Long,
        text: String?,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
        isForceReply: Boolean,
    ): MessageSnapshot =
        synchronized(lock) {
            val state = chats.getOrPut(chatId) { Chat(TgChat(chatId, if (chatId > 0) "private" else "group")) }
            val messageId = ++state.lastMessageId
            val message = MessageSnapshot(state.chat, messageId, BOT_USER, text, richMessage, keyboard)
            state.messages[messageId] = message
            state.events += BotSent(messageId, text, richMessage, keyboard, isForceReply)
            message
        }

    fun botEdited(
        chatId: Long,
        messageId: Long,
        text: String?,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
    ): MessageSnapshot? =
        synchronized(lock) {
            val state = chats[chatId] ?: return null
            val message = state.messages[messageId] ?: return null
            val edited = message.copy(text = text, richMessage = richMessage, keyboard = keyboard)
            state.messages[messageId] = edited
            state.events += BotEdited(messageId, text, richMessage, keyboard)
            edited
        }

    fun botDeleted(
        chatId: Long,
        messageId: Long,
    ): Boolean =
        synchronized(lock) {
            val state = chats[chatId] ?: return false
            state.messages.remove(messageId) ?: return false
            state.events += BotDeleted(messageId)
            true
        }

    fun botAlerted(
        chatId: Long,
        actor: String?,
        text: String,
        showAlert: Boolean,
    ) = synchronized(lock) {
        chats[chatId]?.events?.add(BotAlerted(actor, text, showAlert))
    }

    fun message(
        chatId: Long,
        messageId: Long,
    ): MessageSnapshot? = synchronized(lock) { chats[chatId]?.messages?.get(messageId) }

    fun firstUser(chatId: Long): TgUser? = synchronized(lock) { chats[chatId]?.firstUser }

    fun clear() = synchronized(lock) { chats.clear() }

    fun timeline(chatId: Long): List<ChatEvent> = synchronized(lock) { chats[chatId]?.events?.toList() ?: emptyList() }
}

internal fun actorOf(user: TgUser): String = user.username ?: user.firstName

val BOT_USER = TgUser(id = 999_999, firstName = "SplitE2EBot", username = "SplitE2EBot", isBot = true)
