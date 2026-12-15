package split.e2e.fake.botapi

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import split.e2e.fake.core.BOT_USER
import split.e2e.fake.core.CallbackUpdate
import split.e2e.fake.core.MessageSnapshot
import split.e2e.fake.core.MessageUpdate
import split.e2e.fake.core.MyChatMemberUpdate
import split.e2e.fake.core.TgChat
import split.e2e.fake.core.TgUser
import split.e2e.fake.core.Update
import split.e2e.fake.core.epochSeconds
import split.e2e.fake.json

internal object TelegramWire {
    fun updateJson(update: Update): JsonObject =
        buildJsonObject {
            put("update_id", update.id)
            when (update) {
                is MessageUpdate -> put("message", messageJson(update.message, update.date, update.replyTo))
                is CallbackUpdate ->
                    put(
                        "callback_query",
                        buildJsonObject {
                            put("id", update.callbackId)
                            put("from", userJson(update.from))
                            update.message?.let { put("message", messageJson(it, update.date)) }
                            put("data", update.data)
                        },
                    )
                is MyChatMemberUpdate -> put("my_chat_member", myChatMemberJson(update))
            }
        }

    fun messageJson(
        message: MessageSnapshot,
        date: Long = epochSeconds(),
        replyTo: MessageSnapshot? = null,
    ): JsonObject =
        buildJsonObject {
            put("message_id", message.messageId)
            message.from?.let { put("from", userJson(it)) }
            put("chat", json.encodeToJsonElement(TgChat.serializer(), message.chat))
            put("date", date)
            message.text?.let { put("text", it) }
            replyTo?.let { put("reply_to_message", messageJson(it, date)) }
        }

    fun administratorJson(user: TgUser): JsonObject =
        buildJsonObject {
            put("status", "creator")
            put("user", userJson(user))
        }

    fun ok(result: JsonElement): String =
        buildJsonObject {
            put("ok", true)
            put("result", result)
        }.toString()

    fun error(
        status: Int,
        description: String,
    ): String =
        buildJsonObject {
            put("ok", false)
            put("error_code", status)
            put("description", description)
        }.toString()

    private fun myChatMemberJson(update: MyChatMemberUpdate): JsonObject =
        buildJsonObject {
            put("chat", json.encodeToJsonElement(TgChat.serializer(), update.chat))
            put("from", userJson(update.from))
            put("date", update.date)
            put("old_chat_member", botMemberJson(update.oldStatus))
            put("new_chat_member", botMemberJson(update.newStatus))
        }

    private fun botMemberJson(status: String): JsonObject =
        buildJsonObject {
            put("status", status)
            put("user", userJson(BOT_USER))
        }

    private fun userJson(user: TgUser): JsonElement = json.encodeToJsonElement(TgUser.serializer(), user)
}
