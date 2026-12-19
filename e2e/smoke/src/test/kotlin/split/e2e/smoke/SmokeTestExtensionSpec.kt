package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.core.test.TestResult
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.types.shouldBeInstanceOf
import io.ktor.http.HttpStatusCode
import java.time.Instant
import kotlin.time.Duration.Companion.milliseconds

private val testStart = Instant.parse("2026-12-13T10:15:30Z")
private val sendPhoto = UnhandledCall("sendPhoto", 404, "method not handled", "{}")

class SmokeTestExtensionSpec :
    StringSpec({
        class World(
            val control: FakeControl = FakeControl(),
        ) {
            val events = mutableListOf<String>()
            val logged = mutableListOf<String>()
            val environment = FakeEnvironment(control, log = { logged += it })
            val extension =
                SmokeTestExtension(
                    environmentOf = { environment },
                    resetDeadline = 300.milliseconds,
                    clock = { testStart },
                )

            suspend fun runTest(
                captureLogs: Boolean = false,
                result: TestResult = TestResult.Success(1.milliseconds),
            ): TestResult {
                control.paths.clear()
                environment.runner.commands.clear()
                return extension.aroundTest(captureLogs) {
                    val execs = environment.runner.commandLines().size
                    events += "test after ${control.paths.joinToString()} and $execs exec"
                    result
                }
            }
        }

        include(
            smokeEnvironmentContract {
                val world = World()
                val runner = world.environment.runner
                ContractWorld(world.environment, world.control, runner, world.logged, FAKE_DB_EXEC)
            },
        )

        "a passing test passes" {
            val world = World()

            world.runTest(captureLogs = true).shouldBeInstanceOf<TestResult.Success>()

            world.logged.shouldBeEmpty()
        }

        "unhandled calls fail a passing test" {
            val world = World(FakeControl(unhandled = listOf(sendPhoto)))

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Failure>()
            result.cause.message shouldContain "sendPhoto (404, method not handled): {}"
        }

        "a failed test prints logs when its spec asks" {
            listOf(
                TestResult.Failure(1.milliseconds, AssertionError("boom")) to FakeControl(),
                TestResult.Success(1.milliseconds) to FakeControl(unhandled = listOf(sendPhoto)),
            ).forEach { (outcome, control) ->
                val world = World(control)

                world.runTest(captureLogs = true, outcome).isErrorOrFailure shouldBe true

                world.environment.runner
                    .commandLines()
                    .filter { it.startsWith("logs") }
                    .shouldBe(listOf(BOT_SERVICE, FAKE_SERVICE).map { "logs --since $testStart $it" })
                world.logged shouldBe listOf("logs of $BOT_SERVICE", "logs of $FAKE_SERVICE")
            }
        }

        "a failed test prints nothing otherwise" {
            val world = World()

            world.runTest(captureLogs = false, TestResult.Failure(1.milliseconds, AssertionError("boom")))

            world.logged.shouldBeEmpty()
            world.environment.runner
                .commandLines()
                .filter { it.startsWith("logs") }
                .shouldBeEmpty()
        }

        "each test starts after the fake and the database are reset" {
            val world = World(FakeControl(resetStatuses = List(2) { HttpStatusCode.Conflict }))

            world.runTest().shouldBeInstanceOf<TestResult.Success>()

            val resets = List(3) { "POST /control/reset" }.joinToString()
            world.events shouldBe listOf("test after $resets and 1 exec")
            world.environment.runner
                .commandLines()
                .single() shouldContain "$FAKE_DB_EXEC sh -c "
        }

        "a reset that never sees every update confirmed fails that test without running it" {
            val world = World(FakeControl(resetStatuses = List(1_000) { HttpStatusCode.Conflict }))

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldContain "confirm every update"
            world.events.shouldBeEmpty()
        }

        "an environment that is down fails the test without running it" {
            val world = World()
            world.environment.alive = false

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldBe "the fake environment is down"
            world.events.shouldBeEmpty()
            world.control.paths.shouldBeEmpty()
        }

        "a failed unhandled check fails the test with its error" {
            val world = World(FakeControl(unhandledStatus = HttpStatusCode.InternalServerError))

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldContain "/control/unhandled"
        }
    })
