package split.e2e.fake.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class TgUser(
    val id: Long,
    @SerialName("first_name") val firstName: String,
    val username: String? = null,
    @SerialName("is_bot") val isBot: Boolean = false,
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
