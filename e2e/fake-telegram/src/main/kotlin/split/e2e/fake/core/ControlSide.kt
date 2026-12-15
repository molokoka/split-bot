package split.e2e.fake.core

import kotlin.time.Duration

interface ControlSide {
    fun userSends(
        chat: TgChat,
        from: TgUser,
        text: String,
        replyToMessageId: Long?,
    ): PostedUpdate

    fun userTaps(
        chat: TgChat,
        from: TgUser,
        messageId: Long,
        data: String,
    ): PostedUpdate

    fun botMembershipChanged(
        chat: TgChat,
        from: TgUser,
        oldStatus: String,
        newStatus: String,
    ): PostedUpdate

    fun timeline(chatId: Long): List<ChatEvent>

    suspend fun awaitConfirmed(
        updateId: Long,
        timeout: Duration? = null,
    ): AwaitOutcome

    fun health(): Health

    fun resetHealth()

    fun unhandled(): List<UnhandledCall>

    // False, clearing nothing, while some update is unconfirmed.
    fun reset(): Boolean
}
