package split.e2e.fake.core

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

enum class AwaitOutcome { CONFIRMED, TIMED_OUT, UNKNOWN }

private class QueuedUpdate<T>(
    val id: Long,
    val update: T,
)

// A confirmed update is never returned again, even to a poll with no offset (a restarted bot).
class UpdateQueue<T> {
    private val lock = Any()
    private val updates = mutableListOf<QueuedUpdate<T>>()
    private var nextId = 1L
    private var highestOffset = 0L
    private var polled = false
    private var resets = 0
    private val changes = MutableStateFlow(0L)

    fun enqueue(build: (Long) -> T): Long {
        val id =
            synchronized(lock) {
                val id = nextId++
                updates += QueuedUpdate(id, build(id))
                id
            }
        changed()
        return id
    }

    suspend fun poll(
        offset: Long?,
        timeoutSeconds: Int,
    ): List<T> {
        val resetsAtStart =
            synchronized(lock) {
                polled = true
                if (offset != null) highestOffset = maxOf(highestOffset, offset)
                resets
            }
        changed()
        val ready = deliverable()
        if (ready.isNotEmpty() || timeoutSeconds <= 0) return ready
        return withTimeoutOrNull(timeoutSeconds.seconds) {
            changes.first { deliverable().isNotEmpty() || synchronized(lock) { resets != resetsAtStart } }
            deliverable()
        } ?: emptyList()
    }

    suspend fun awaitConfirmed(
        updateId: Long,
        timeout: Duration,
    ): AwaitOutcome {
        if (synchronized(lock) { updateId < 1 || updateId >= nextId }) return AwaitOutcome.UNKNOWN
        val confirmed = withTimeoutOrNull(timeout) { changes.first { isConfirmed(updateId) } } != null
        return if (confirmed || isConfirmed(updateId)) AwaitOutcome.CONFIRMED else AwaitOutcome.TIMED_OUT
    }

    fun allConfirmed(): Boolean = synchronized(lock) { updates.all { it.id < highestOffset } }

    fun hasBeenPolled(): Boolean = synchronized(lock) { polled }

    // Also releases held polls, so the next poll comes from whoever polls now.
    fun resetPolled() {
        synchronized(lock) {
            polled = false
            resets++
        }
        changed()
    }

    private fun isConfirmed(updateId: Long): Boolean = synchronized(lock) { highestOffset > updateId }

    private fun deliverable(): List<T> =
        synchronized(lock) {
            updates.filter { it.id >= highestOffset }.map { it.update }
        }

    private fun changed() = changes.update { it + 1 }
}
