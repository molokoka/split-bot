package split.e2e.fake.core

import kotlinx.serialization.json.JsonElement

data class MessageSnapshot(
    val chat: TgChat,
    val messageId: Long,
    val from: TgUser?,
    val text: String?,
    val richMessage: JsonElement?,
    val keyboard: List<List<Button>>?,
)
