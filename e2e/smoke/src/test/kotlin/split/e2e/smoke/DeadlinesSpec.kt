package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import kotlinx.coroutines.CancellationException
import kotlin.time.Duration.Companion.milliseconds

class DeadlinesSpec :
    StringSpec({
        "a timeout carries the condition's last error as its cause" {
            val error =
                shouldThrow<DeadlineExceeded> {
                    waitUntil(50.milliseconds, "the port-forward", 10.milliseconds) { error("connection refused") }
                }

            error.message shouldContain "the port-forward"
            error.cause?.message shouldBe "connection refused"
        }

        "a cancelled condition cancels the wait instead of retrying" {
            var calls = 0

            shouldThrow<CancellationException> {
                waitUntil(1000.milliseconds, "anything", 10.milliseconds) {
                    calls++
                    throw CancellationException("cancelled")
                }
            }

            calls shouldBe 1
        }
    })
