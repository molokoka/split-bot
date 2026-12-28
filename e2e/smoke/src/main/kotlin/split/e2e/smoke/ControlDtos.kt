package split.e2e.smoke

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The fake-telegram control API's JSON. Kept as a copy here, not shared, so the suite depends on no other module.

val controlJson =
    Json {
        classDiscriminator = "type"
        ignoreUnknownKeys = true
        explicitNulls = false
    }

@Serializable
data class TgUser(
    val id: Long,
    @SerialName("first_name") val firstName: String,
    val username: String? = null,
)

@Serializable
data class TgChat(
    val id: Long,
    val type: String,
)

@Serializable
data class Button(
    val text: String,
    @SerialName("callback_data") val callbackData: String? = null,
    val url: String? = null,
)

@Serializable
sealed interface PostUpdate

@Serializable
@SerialName("message")
data class PostMessage(
    val chat: TgChat,
    val from: TgUser,
    val text: String,
    val replyToMessageId: Long? = null,
) : PostUpdate

@Serializable
@SerialName("my_chat_member")
data class PostMyChatMember(
    val chat: TgChat,
    val from: TgUser,
    val oldStatus: String,
    val newStatus: String,
) : PostUpdate

@Serializable
@SerialName("callback_query")
data class PostCallbackQuery(
    val chat: TgChat,
    val from: TgUser,
    val messageId: Long,
    val data: String,
) : PostUpdate

@Serializable
data class PostedUpdate(
    val updateId: Long,
    val messageId: Long? = null,
)

@Serializable
sealed interface RichBlock

@Serializable
@SerialName("paragraph")
data class RichParagraph(
    val text: String,
) : RichBlock

@Serializable
@SerialName("table")
data class RichTable(
    val cells: List<List<RichTableCell>>,
    val caption: String? = null,
) : RichBlock

@Serializable
data class RichTableCell(
    val text: String,
)

@Serializable
data class RichMessage(
    val blocks: List<RichBlock> = emptyList(),
    val html: String? = null,
)

@Serializable
sealed interface ChatEvent

@Serializable
@SerialName("user_sent")
data class UserSent(
    val actor: String,
    val messageId: Long,
    val text: String,
    val replyToMessageId: Long? = null,
) : ChatEvent

@Serializable
@SerialName("user_tapped")
data class UserTapped(
    val actor: String,
    val messageId: Long,
    val label: String,
    val callbackData: String,
) : ChatEvent

@Serializable
@SerialName("bot_membership_changed")
data class BotMembershipChanged(
    val actor: String,
    val oldStatus: String,
    val newStatus: String,
) : ChatEvent

@Serializable
@SerialName("bot_sent")
data class BotSent(
    val messageId: Long,
    val text: String? = null,
    val richMessage: RichMessage? = null,
    val keyboard: List<List<Button>>? = null,
    val isForceReply: Boolean = false,
) : ChatEvent

@Serializable
@SerialName("bot_edited")
data class BotEdited(
    val messageId: Long,
    val text: String? = null,
    val richMessage: RichMessage? = null,
    val keyboard: List<List<Button>>? = null,
) : ChatEvent

@Serializable
@SerialName("bot_deleted")
data class BotDeleted(
    val messageId: Long,
) : ChatEvent

@Serializable
@SerialName("bot_alerted")
data class BotAlerted(
    val actor: String?,
    val text: String,
    val showAlert: Boolean = false,
) : ChatEvent

@Serializable
data class UnhandledCall(
    val method: String,
    val status: Int,
    val reason: String,
    val body: String,
)

@Serializable
data class Health(
    val botPolling: Boolean,
)
