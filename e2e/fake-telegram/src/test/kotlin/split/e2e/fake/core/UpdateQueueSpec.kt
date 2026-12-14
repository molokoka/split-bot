package split.e2e.fake.core

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.longs.shouldBeLessThan
import io.kotest.matchers.shouldBe
import io.kotest.property.Arb
import io.kotest.property.arbitrary.bind
import io.kotest.property.arbitrary.int
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.long
import io.kotest.property.arbitrary.orNull
import io.kotest.property.checkAll
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.yield
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource

private typealias IdQueue = UpdateQueue<Long>

private fun IdQueue.enqueueBlank(): Long = enqueue { id -> id }

private fun IdQueue.enqueueBlank(count: Int) = repeat(count) { enqueueBlank() }

private suspend fun IdQueue.pollIds(
    offset: Long?,
    timeoutSeconds: Int = 0,
): List<Long> = poll(offset, timeoutSeconds)

class UpdateQueueSpec :
    StringSpec({
        "no offset returns only updates at or above the highest offset seen" {
            val queue = IdQueue()
            queue.enqueueBlank(3)

            queue.pollIds(offset = 2) shouldBe listOf(2L, 3L)
            queue.pollIds(offset = null) shouldBe listOf(2L, 3L)
        }

        "after a restart a bot polling with no offset gets only the unconfirmed update" {
            val queue = IdQueue()
            queue.enqueueBlank(6)
            queue.pollIds(offset = 6) shouldBe listOf(6L)

            queue.pollIds(offset = null) shouldBe listOf(6L)
        }

        "a fresh queue polled with no offset returns everything queued" {
            val queue = IdQueue()
            queue.enqueueBlank(2)

            queue.pollIds(offset = null) shouldBe listOf(1L, 2L)
        }

        "an offset at the update returns it, one above confirms it" {
            val queue = IdQueue()
            queue.enqueueBlank(5)

            queue.pollIds(offset = 5) shouldBe listOf(5L)
            queue.awaitConfirmed(5, 0.milliseconds) shouldBe AwaitOutcome.TIMED_OUT
            queue.pollIds(offset = 6).shouldBeEmpty()
            queue.awaitConfirmed(5, 0.milliseconds) shouldBe AwaitOutcome.CONFIRMED
        }

        "a lower offset after a higher one does not bring confirmed updates back" {
            val queue = IdQueue()
            queue.enqueueBlank(4)
            queue.pollIds(offset = 4)

            queue.pollIds(offset = 2) shouldBe listOf(4L)
        }

        "a held poll returns as soon as an update is queued" {
            val queue = IdQueue()
            val start = TimeSource.Monotonic.markNow()
            val ids =
                coroutineScope {
                    val poll = async { queue.pollIds(offset = null, timeoutSeconds = 30) }
                    yield()
                    queue.enqueueBlank()
                    poll.await()
                }

            ids shouldBe listOf(1L)
            start.elapsedNow().inWholeSeconds shouldBeLessThan 5
        }

        "a held poll with nothing queued returns empty after its timeout" {
            val queue = IdQueue()
            val start = TimeSource.Monotonic.markNow()

            queue.pollIds(offset = null, timeoutSeconds = 1).shouldBeEmpty()
            (start.elapsedNow() >= 1.seconds) shouldBe true
        }

        "a zero timeout with nothing queued returns empty at once" {
            val queue = IdQueue()
            val start = TimeSource.Monotonic.markNow()

            queue.pollIds(offset = 7, timeoutSeconds = 0).shouldBeEmpty()
            start.elapsedNow().inWholeMilliseconds shouldBeLessThan 500
        }

        "await on a never-enqueued update is unknown" {
            IdQueue().awaitConfirmed(1, 0.milliseconds) shouldBe AwaitOutcome.UNKNOWN
        }

        "await answers once a later poll confirms the update" {
            val queue = IdQueue()
            queue.enqueueBlank()
            val outcome =
                coroutineScope {
                    val waiting = async { queue.awaitConfirmed(1, 5.seconds) }
                    yield()
                    queue.pollIds(offset = 2)
                    waiting.await()
                }
            outcome shouldBe AwaitOutcome.CONFIRMED
        }

        "the queue reports polling only after getUpdates, and forgets it on reset" {
            val queue = IdQueue()
            queue.hasBeenPolled() shouldBe false
            queue.pollIds(offset = null)
            queue.hasBeenPolled() shouldBe true

            queue.resetPolled()

            queue.hasBeenPolled() shouldBe false
        }

        "a reset releases a held poll at once, so the next poll comes from whoever polls now" {
            val queue = IdQueue()
            val start = TimeSource.Monotonic.markNow()
            val ids =
                coroutineScope {
                    val poll = async { queue.pollIds(offset = null, timeoutSeconds = 30) }
                    yield()
                    queue.resetPolled()
                    poll.await()
                }

            ids.shouldBeEmpty()
            start.elapsedNow().inWholeSeconds shouldBeLessThan 5
        }

        "a confirmed update is never delivered again" {
            val step = Arb.bind(Arb.int(0..4), Arb.long(0L..20L).orNull(0.3)) { count, offset -> count to offset }
            val steps = Arb.list(step, 1..30)
            checkAll(steps) { pollSteps ->
                val queue = IdQueue()
                var highestOffset = 0L
                pollSteps.forEach { (count, offset) ->
                    queue.enqueueBlank(count)
                    if (offset != null) highestOffset = maxOf(highestOffset, offset)
                    queue.pollIds(offset).forEach { id -> (id >= highestOffset) shouldBe true }
                }
            }
        }

        "await never succeeds before the offset passes" {
            checkAll(Arb.int(1..10), Arb.list(Arb.long(0L..12L).orNull(0.3), 0..10)) { count, offsets ->
                val queue = IdQueue()
                queue.enqueueBlank(count)
                var highestOffset = 0L
                offsets.forEach { offset ->
                    queue.pollIds(offset)
                    if (offset != null) highestOffset = maxOf(highestOffset, offset)
                    (1L..count).forEach { id ->
                        val confirmed = queue.awaitConfirmed(id, 0.milliseconds) == AwaitOutcome.CONFIRMED
                        confirmed shouldBe (highestOffset > id)
                    }
                }
            }
        }
    })
