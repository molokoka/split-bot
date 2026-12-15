package split.e2e.fake.control

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import split.e2e.fake.core.TgChat
import split.e2e.fake.core.TgUser

@Serializable
sealed interface PostUpdate {
    val chat: TgChat
    val from: TgUser
}

@Serializable
@SerialName("message")
data class PostMessage(
    override val chat: TgChat,
    override val from: TgUser,
    val text: String,
    val replyToMessageId: Long? = null,
) : PostUpdate

@Serializable
@SerialName("my_chat_member")
data class PostMyChatMember(
    override val chat: TgChat,
    override val from: TgUser,
    val oldStatus: String,
    val newStatus: String,
) : PostUpdate

@Serializable
@SerialName("callback_query")
data class PostCallbackQuery(
    override val chat: TgChat,
    override val from: TgUser,
    val messageId: Long,
    val data: String,
) : PostUpdate
