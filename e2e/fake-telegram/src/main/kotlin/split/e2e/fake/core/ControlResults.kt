package split.e2e.fake.core

import kotlinx.serialization.Serializable

@Serializable
data class PostedUpdate(
    val updateId: Long,
    val messageId: Long? = null,
)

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
