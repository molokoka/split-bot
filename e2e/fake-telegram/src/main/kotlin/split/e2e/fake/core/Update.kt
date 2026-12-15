package split.e2e.fake.core

sealed interface Update {
    val id: Long
    val date: Long
}

data class MessageUpdate(
    override val id: Long,
    override val date: Long,
    val message: MessageSnapshot,
    val replyTo: MessageSnapshot?,
) : Update

data class CallbackUpdate(
    override val id: Long,
    override val date: Long,
    val callbackId: String,
    val from: TgUser,
    val message: MessageSnapshot?,
    val data: String,
) : Update

data class MyChatMemberUpdate(
    override val id: Long,
    override val date: Long,
    val chat: TgChat,
    val from: TgUser,
    val oldStatus: String,
    val newStatus: String,
) : Update
