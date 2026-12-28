package split.e2e.fake.botapi

import io.ktor.http.HttpMethod
import io.ktor.server.request.receiveText
import io.ktor.server.routing.RoutingCall
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import split.e2e.fake.core.Button
import split.e2e.fake.json

internal class Markup(
    val keyboard: List<List<Button>>?,
    val isForceReply: Boolean,
)

internal class BotCall(
    val method: String,
    private val params: JsonObject,
    val rawBody: String,
) {
    val chatId: Long get() = requiredLong("chat_id")
    val messageId: Long get() = requiredLong("message_id")
    val text: String? get() = string("text")
    val richMessage: JsonElement? get() = element("rich_message")
    val hasInvalidRichMessage: Boolean
        get() {
            val contents = (richMessage as? JsonObject)?.keys.orEmpty().count { it in RICH_CONTENT_FIELDS }
            return (method == "sendRichMessage" || richMessage != null) && contents != 1
        }

    val markup: Markup
        get() {
            val markup = element("reply_markup") as? JsonObject ?: return Markup(null, false)
            val keyboard = markup["inline_keyboard"]?.let { json.decodeFromJsonElement(keyboardSerializer, it) }
            val forceReply = (markup["force_reply"] as? JsonPrimitive)?.boolean ?: false
            return Markup(keyboard, forceReply)
        }

    fun long(name: String): Long? = (params[name] as? JsonPrimitive)?.contentOrNull?.toLongOrNull()

    fun string(name: String): String? = (params[name] as? JsonPrimitive)?.contentOrNull

    fun boolean(name: String): Boolean = (params[name] as? JsonPrimitive)?.booleanOrNull ?: false

    private fun requiredLong(name: String): Long = checkNotNull(long(name)) { "$method needs $name" }

    private fun element(name: String): JsonElement? {
        val value = params[name]
        return if (value is JsonPrimitive && value.contentOrNull == null) null else value
    }
}

// The Bot API takes parameters from the query string and from a JSON body alike.
internal suspend fun RoutingCall.receiveBotCall(): BotCall {
    val body = if (request.local.method == HttpMethod.Post) receiveText() else ""
    val params =
        buildMap<String, JsonElement> {
            request.queryParameters.forEach { name, values -> put(name, JsonPrimitive(values.first())) }
            if (body.isNotBlank()) putAll(json.parseToJsonElement(body).jsonObject)
        }
    return BotCall(parameters["method"]!!, JsonObject(params), body)
}

private val RICH_CONTENT_FIELDS = setOf("html", "markdown", "blocks")
private val keyboardSerializer = ListSerializer(ListSerializer(Button.serializer()))
