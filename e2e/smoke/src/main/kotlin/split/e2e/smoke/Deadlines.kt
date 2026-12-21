package split.e2e.smoke

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource

object Deadlines {
    val BOT_POLLING: Duration = 120.seconds
    val AWAIT: Duration = 15.seconds
    val COMMAND: Duration = 10.minutes
}

class DeadlineExceeded(
    message: String,
    cause: Throwable? = null,
) : IllegalStateException(message, cause)

suspend fun waitUntil(
    deadline: Duration,
    what: String,
    pollInterval: Duration = 250.milliseconds,
    condition: suspend () -> Boolean,
) {
    val start = TimeSource.Monotonic.markNow()
    var lastError: Throwable? = null
    while (true) {
        val holds =
            try {
                condition()
            } catch (e: CancellationException) {
                throw e
            } catch (
                @Suppress("TooGenericExceptionCaught") e: Exception,
            ) {
                lastError = e
                false
            }
        if (holds) return
        if (start.elapsedNow() >= deadline) {
            throw DeadlineExceeded("Timed out after $deadline waiting for $what", lastError)
        }
        delay(pollInterval)
    }
}
