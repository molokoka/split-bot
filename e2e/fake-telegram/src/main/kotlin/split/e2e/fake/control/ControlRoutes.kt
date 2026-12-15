package split.e2e.fake.control

import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.server.request.receiveText
import io.ktor.server.response.respondText
import io.ktor.server.routing.Route
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.route
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import split.e2e.fake.core.AwaitOutcome
import split.e2e.fake.core.ChatEvent
import split.e2e.fake.core.ControlSide
import split.e2e.fake.core.Health
import split.e2e.fake.core.PostedUpdate
import split.e2e.fake.core.UnhandledCall
import split.e2e.fake.json
import kotlin.time.Duration.Companion.milliseconds

internal fun Route.controlRoutes(control: ControlSide) {
    route("/control") {
        post("/updates") {
            val posted =
                when (val update = json.decodeFromString(PostUpdate.serializer(), call.receiveText())) {
                    is PostMessage -> control.userSends(update.chat, update.from, update.text, update.replyToMessageId)
                    is PostCallbackQuery -> control.userTaps(update.chat, update.from, update.messageId, update.data)
                    is PostMyChatMember ->
                        control.botMembershipChanged(update.chat, update.from, update.oldStatus, update.newStatus)
                }
            call.respondJson(PostedUpdate.serializer(), posted)
        }
        get("/chats/{chatId}") {
            val chatId = call.parameters["chatId"]!!.toLong()
            call.respondJson(ListSerializer(ChatEvent.serializer()), control.timeline(chatId))
        }
        get("/await") {
            val updateId = call.request.queryParameters["updateId"]!!.toLong()
            val timeout =
                call.request.queryParameters["timeoutMs"]
                    ?.toLong()
                    ?.milliseconds
            val status =
                when (control.awaitConfirmed(updateId, timeout)) {
                    AwaitOutcome.CONFIRMED -> HttpStatusCode.OK
                    AwaitOutcome.TIMED_OUT -> HttpStatusCode.RequestTimeout
                    AwaitOutcome.UNKNOWN -> HttpStatusCode.NotFound
                }
            call.respondText("", status = status)
        }
        get("/unhandled") {
            call.respondJson(ListSerializer(UnhandledCall.serializer()), control.unhandled())
        }
        get("/health") {
            call.respondJson(Health.serializer(), control.health())
        }
        post("/reset") {
            val status = if (control.reset()) HttpStatusCode.OK else HttpStatusCode.Conflict
            call.respondText("", status = status)
        }
        post("/health/reset") {
            control.resetHealth()
            call.respondText("", status = HttpStatusCode.OK)
        }
    }
}

private suspend fun <T> RoutingCall.respondJson(
    serializer: KSerializer<T>,
    value: T,
) = respondText(json.encodeToString(serializer, value), ContentType.Application.Json)
