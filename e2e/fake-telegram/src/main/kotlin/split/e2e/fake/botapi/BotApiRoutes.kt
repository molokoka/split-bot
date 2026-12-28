package split.e2e.fake.botapi

import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.server.response.respondText
import io.ktor.server.routing.Route
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.route
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import split.e2e.fake.core.BotSide
import split.e2e.fake.core.UnhandledCall

internal fun Route.botApiRoutes(bot: BotSide) {
    val api = BotApi(bot)
    route("/bot{token}/{method}") {
        handle {
            call.respond(api.answer(call.receiveBotCall()))
        }
    }
}

private val TRUE = JsonPrimitive(true)

private sealed interface BotReply {
    class Ok(
        val result: JsonElement,
    ) : BotReply

    class Error(
        val status: HttpStatusCode,
        val description: String,
    ) : BotReply
}

private class BotApi(
    private val bot: BotSide,
) {
    suspend fun answer(call: BotCall): BotReply =
        if (call.hasInvalidRichMessage) {
            unhandled(call, HttpStatusCode.BadRequest, "rich message needs exactly one of html, markdown and blocks")
        } else {
            when (call.method) {
                "getUpdates" -> getUpdates(call)
                "sendMessage" -> sendMessage(call)
                "sendRichMessage" -> sendRichMessage(call)
                "editMessageText" -> editMessageText(call)
                "deleteMessage" -> deleteMessage(call)
                "answerCallbackQuery" -> answerCallbackQuery(call)
                "getChatAdministrators" -> getChatAdministrators(call)
                "setMyCommands" -> BotReply.Ok(TRUE)
                else -> unhandled(call, HttpStatusCode.NotFound, "method not found")
            }
        }

    private suspend fun getUpdates(call: BotCall): BotReply {
        val updates = bot.poll(offset = call.long("offset"), timeoutSeconds = call.long("timeout")?.toInt() ?: 0)
        return BotReply.Ok(JsonArray(updates.map(TelegramWire::updateJson)))
    }

    private fun sendMessage(call: BotCall): BotReply {
        val markup = call.markup
        val sent = bot.send(call.chatId, call.text, markup.keyboard, markup.isForceReply)
        return BotReply.Ok(TelegramWire.messageJson(sent))
    }

    private fun sendRichMessage(call: BotCall): BotReply {
        val sent = bot.sendRich(call.chatId, call.richMessage, call.markup.keyboard)
        return BotReply.Ok(TelegramWire.messageJson(sent))
    }

    private fun editMessageText(call: BotCall): BotReply {
        val edited =
            bot.edit(call.chatId, call.messageId, call.text, call.richMessage, call.markup.keyboard, call.rawBody)
                ?: return messageNotFound(call)
        return BotReply.Ok(TelegramWire.messageJson(edited))
    }

    private fun deleteMessage(call: BotCall): BotReply {
        val deleted = bot.delete(call.chatId, call.messageId, call.rawBody)
        return if (deleted) BotReply.Ok(TRUE) else messageNotFound(call)
    }

    private fun answerCallbackQuery(call: BotCall): BotReply {
        bot.answerCallback(call.string("callback_query_id"), call.text, call.boolean("show_alert"))
        return BotReply.Ok(TRUE)
    }

    private fun getChatAdministrators(call: BotCall): BotReply {
        val admins = bot.administrators(call.chatId)
        return BotReply.Ok(JsonArray(admins.map(TelegramWire::administratorJson)))
    }

    private fun unhandled(
        call: BotCall,
        status: HttpStatusCode,
        reason: String,
    ): BotReply {
        bot.recordUnhandled(UnhandledCall(call.method, status.value, reason, call.rawBody))
        return BotReply.Error(status, "${status.description}: $reason")
    }

    private fun messageNotFound(call: BotCall): BotReply =
        BotReply.Error(HttpStatusCode.BadRequest, "Bad Request: message to ${call.method} not found")
}

private suspend fun RoutingCall.respond(reply: BotReply) =
    when (reply) {
        is BotReply.Ok -> respondText(TelegramWire.ok(reply.result), ContentType.Application.Json)
        is BotReply.Error -> {
            val body = TelegramWire.error(reply.status.value, reply.description)
            respondText(body, ContentType.Application.Json, reply.status)
        }
    }
