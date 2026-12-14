package split.e2e.smoke

import io.ktor.client.HttpClient
import io.ktor.client.engine.cio.CIO
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer

class AwaitFailed(
    message: String,
) : IllegalStateException(message)

class ControlClient(
    private val baseUrl: String,
    private val httpClient: HttpClient = defaultHttpClient(),
) : AutoCloseable {
    suspend fun postUpdate(update: PostUpdate): PostedUpdate {
        val response =
            httpClient.post("$baseUrl/control/updates") {
                contentType(ContentType.Application.Json)
                setBody(controlJson.encodeToString(PostUpdate.serializer(), update))
            }
        return response.decode(PostedUpdate.serializer())
    }

    // Returns once the bot has finished handling [updateId]: it has asked getUpdates for a later offset.
    suspend fun await(updateId: Long) {
        val timeoutMs = Deadlines.AWAIT.inWholeMilliseconds
        val response = httpClient.get("$baseUrl/control/await?updateId=$updateId&timeoutMs=$timeoutMs")
        val failure =
            when (response.status) {
                HttpStatusCode.OK -> return
                HttpStatusCode.RequestTimeout -> "The bot did not finish update $updateId within ${Deadlines.AWAIT}"
                HttpStatusCode.NotFound -> "Update $updateId was never enqueued"
                else -> "Awaiting update $updateId answered ${response.status}"
            }
        throw AwaitFailed(failure)
    }

    suspend fun chat(chatId: Long): List<ChatEvent> =
        httpClient.get("$baseUrl/control/chats/$chatId").decode(ListSerializer(ChatEvent.serializer()))

    suspend fun unhandled(): List<UnhandledCall> =
        httpClient.get("$baseUrl/control/unhandled").decode(ListSerializer(UnhandledCall.serializer()))

    suspend fun health(): Health = httpClient.get("$baseUrl/control/health").decode(Health.serializer())

    suspend fun reset(): Boolean {
        val response = httpClient.post("$baseUrl/control/reset")
        return when (response.status) {
            HttpStatusCode.OK -> true
            HttpStatusCode.Conflict -> false
            else -> error("Resetting fake-telegram answered ${response.status}")
        }
    }

    // Forgets earlier polls, so health shows polling again only once whoever polls now has polled.
    suspend fun resetHealth() {
        val response = httpClient.post("$baseUrl/control/health/reset")
        check(response.status.isSuccess()) { "Resetting health answered ${response.status}" }
    }

    override fun close() = httpClient.close()

    private suspend fun <T> HttpResponse.decode(serializer: KSerializer<T>): T {
        check(status.isSuccess()) { "${call.request.url} answered $status: ${bodyAsText()}" }
        return controlJson.decodeFromString(serializer, bodyAsText())
    }
}

private fun defaultHttpClient(): HttpClient =
    HttpClient(CIO) {
        install(HttpTimeout) {
            requestTimeoutMillis = (Deadlines.AWAIT * 2).inWholeMilliseconds
        }
    }
