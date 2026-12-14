package split.e2e.fake.core

import kotlinx.serialization.json.JsonElement

interface BotSide {
    suspend fun poll(
        offset: Long?,
        timeoutSeconds: Int,
    ): List<Update>

    fun send(
        chatId: Long,
        text: String?,
        keyboard: List<List<Button>>?,
        isForceReply: Boolean,
    ): MessageSnapshot

    fun sendRich(
        chatId: Long,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
    ): MessageSnapshot

    @Suppress("LongParameterList")
    fun edit(
        chatId: Long,
        messageId: Long,
        text: String?,
        richMessage: JsonElement?,
        keyboard: List<List<Button>>?,
        rawBody: String,
    ): MessageSnapshot?

    fun delete(
        chatId: Long,
        messageId: Long,
        rawBody: String,
    ): Boolean

    fun answerCallback(
        callbackId: String?,
        text: String?,
        showAlert: Boolean,
    )

    fun administrators(chatId: Long): List<TgUser>

    fun recordUnhandled(call: UnhandledCall)
}
