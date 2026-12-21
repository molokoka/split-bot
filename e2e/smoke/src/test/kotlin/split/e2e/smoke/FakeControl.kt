package split.e2e.smoke

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.serialization.builtins.ListSerializer

class FakeControl(
    var timeline: List<ChatEvent> = emptyList(),
    var awaitStatus: HttpStatusCode = HttpStatusCode.OK,
    var health: Health = Health(botPolling = true),
    var unhandled: List<UnhandledCall> = emptyList(),
    var unhandledStatus: HttpStatusCode = HttpStatusCode.OK,
    resetStatuses: List<HttpStatusCode> = emptyList(),
) {
    private val pendingResetStatuses = ArrayDeque(resetStatuses)
    val posted = mutableListOf<PostUpdate>()
    val awaited = mutableListOf<Long>()
    val paths = mutableListOf<String>()
    private var nextUpdateId = FIRST_UPDATE_ID

    private val json = headersOf(HttpHeaders.ContentType, "application/json")

    private val engine =
        MockEngine { request ->
            val path = request.url.encodedPath
            paths += "${request.method.value} $path"
            when {
                request.method == HttpMethod.Post && path == "/control/updates" -> {
                    posted += controlJson.decodeFromString(PostUpdate.serializer(), String(request.body.toByteArray()))
                    val body = controlJson.encodeToString(PostedUpdate.serializer(), PostedUpdate(nextUpdateId++))
                    respond(body, HttpStatusCode.OK, json)
                }
                path == "/control/await" -> {
                    awaited += request.url.parameters["updateId"]!!.toLong()
                    respond("", awaitStatus)
                }
                path.startsWith("/control/chats/") ->
                    respond(
                        controlJson.encodeToString(ListSerializer(ChatEvent.serializer()), timeline),
                        HttpStatusCode.OK,
                        json,
                    )
                path == "/control/health" ->
                    respond(
                        controlJson.encodeToString(Health.serializer(), health),
                        HttpStatusCode.OK,
                        json,
                    )
                path == "/control/health/reset" -> respond("", HttpStatusCode.OK)
                path == "/control/reset" -> respond("", pendingResetStatuses.removeFirstOrNull() ?: HttpStatusCode.OK)
                path == "/control/unhandled" ->
                    respond(
                        controlJson.encodeToString(ListSerializer(UnhandledCall.serializer()), unhandled),
                        unhandledStatus,
                        json,
                    )
                else -> respond("", HttpStatusCode.NotFound)
            }
        }

    // A fresh client each time, so closing one (as ComposeStack.down does) leaves the fake usable.
    val client: ControlClient get() = ControlClient("http://fake", HttpClient(engine))
}

const val FIRST_UPDATE_ID = 100L
