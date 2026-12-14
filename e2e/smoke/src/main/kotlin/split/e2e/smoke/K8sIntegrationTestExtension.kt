package split.e2e.smoke

import io.kotest.core.extensions.TestCaseExtension
import io.kotest.core.test.TestCase
import io.kotest.core.test.TestResult
import kotlinx.coroutines.CancellationException
import java.time.Instant
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds

// Prints the bot's and the fake's logs since a failed test started; honoured by K8sIntegrationTestExtension.
@Target(AnnotationTarget.CLASS)
annotation class CaptureK8sLogs

class K8sIntegrationTestExtension(
    private val run: () -> RunNamespace = { SmokeRun.namespace },
    private val resetDeadline: Duration = Deadlines.AWAIT,
    private val clock: () -> Instant = Instant::now,
) : TestCaseExtension {
    val cluster: RunNamespace get() = run()

    override suspend fun intercept(
        testCase: TestCase,
        execute: suspend (TestCase) -> TestResult,
    ): TestResult {
        val captureLogs = testCase.spec::class.java.isAnnotationPresent(CaptureK8sLogs::class.java)
        return aroundTest(captureLogs) { execute(testCase) }
    }

    suspend fun aroundTest(
        captureLogs: Boolean,
        test: suspend () -> TestResult,
    ): TestResult {
        val started = clock()
        var result =
            try {
                reset()
                val outcome = test()
                if (outcome.isSuccess) checkNoUnhandledCalls(outcome) else outcome
            } catch (e: CancellationException) {
                throw e
            } catch (
                @Suppress("TooGenericExceptionCaught") e: Exception,
            ) {
                TestResult.Error(0.milliseconds, e)
            }
        if (captureLogs && result.isErrorOrFailure) {
            val printFailure = runCatching { cluster.printLogs(since = started) }.exceptionOrNull()
            if (printFailure != null) result = withCleanupError(result, printFailure)
        }
        return result
    }

    private suspend fun reset() {
        cluster.checkPortForwardAlive()
        // A 409 means the bot is still mid-batch, so retrying it is also how we wait for every update to be confirmed.
        waitUntil(resetDeadline, "fake-telegram to confirm every update", failFast = cluster::checkPortForwardAlive) {
            cluster.control.reset()
        }
        cluster.botDatabase().reset()
    }

    private suspend fun checkNoUnhandledCalls(result: TestResult): TestResult {
        val unhandled = cluster.control.unhandled()
        if (unhandled.isEmpty()) return result
        val calls = unhandled.joinToString("\n") { "  ${it.method} (${it.status}, ${it.reason}): ${it.body}" }
        val failure = AssertionError("The bot made calls fake-telegram does not handle:\n$calls")
        return TestResult.Failure(result.duration, failure)
    }
}

// A test's own failure says more than a failed log print, so the print error rides along as suppressed.
private fun withCleanupError(
    result: TestResult,
    error: Throwable,
): TestResult {
    val cause = result.errorOrNull ?: return TestResult.Error(result.duration, error)
    cause.addSuppressed(error)
    return result
}
