package split.e2e.fake.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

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
    val richMessage: JsonElement? = null,
    val keyboard: List<List<Button>>? = null,
    val isForceReply: Boolean = false,
) : ChatEvent

@Serializable
@SerialName("bot_edited")
data class BotEdited(
    val messageId: Long,
    val text: String? = null,
    val richMessage: JsonElement? = null,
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
