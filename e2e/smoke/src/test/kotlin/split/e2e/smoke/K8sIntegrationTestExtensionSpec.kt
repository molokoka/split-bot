package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.core.test.TestResult
import io.kotest.engine.spec.tempdir
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.collections.shouldContainInOrder
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.types.shouldBeInstanceOf
import io.ktor.http.HttpStatusCode
import java.io.File
import java.time.Instant
import kotlin.time.Duration.Companion.milliseconds

private val testStart = Instant.parse("2026-12-13T10:15:30Z")

class K8sIntegrationTestExtensionSpec :
    StringSpec({
        class World(
            val control: FakeControl = FakeControl(),
        ) {
            val events = mutableListOf<String>()
            val logged = mutableListOf<String>()
            val runner =
                RecordingCommandRunner { command ->
                    events += command.firstOrNull { it == "exec" || it == "logs" }?.let { "kubectl $it" } ?: "kubectl"
                    if ("logs" in command) ok("logs of ${command.first { it.startsWith("deployment/") }}") else ok()
                }
            val namespace =
                RunNamespace(
                    kubectl = Kubectl(runner, File("/kubeconfig")),
                    repoRoot = tempdir(),
                    runId = "run1",
                    controlFor = { control.client },
                    log = { logged += it },
                    pollingDeadline = 300.milliseconds,
                )
            val extension =
                K8sIntegrationTestExtension(
                    run = { namespace },
                    resetDeadline = 300.milliseconds,
                    clock = { testStart },
                )

            suspend fun started(): World = apply { namespace.start() }

            suspend fun runTest(
                captureLogs: Boolean = false,
                result: TestResult = TestResult.Success(1.milliseconds),
            ): TestResult {
                control.paths.clear()
                events.clear()
                runner.commands.clear()
                return extension.aroundTest(captureLogs) {
                    events += "test"
                    result
                }
            }
        }

        "reset waits for every update to be confirmed" {
            val world = World(FakeControl(resetStatuses = List(2) { HttpStatusCode.Conflict })).started()

            world.runTest().shouldBeInstanceOf<TestResult.Success>()

            world.control.paths
                .filter { it == "POST /control/reset" }
                .size shouldBe 3
            world.events shouldContainInOrder listOf("kubectl exec", "test")
            world.runner.commandLines().first() shouldContain "-c sqlite"
        }

        "a reset that never sees every update confirmed fails that test without running it" {
            val world = World(FakeControl(resetStatuses = List(1_000) { HttpStatusCode.Conflict })).started()

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldContain "confirm every update"
            world.events.shouldBeEmpty()
        }

        "a dead port-forward fails the test" {
            val world = World().started()
            world.runner.processesAlive = false

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldBe "kubectl port-forward to fake-telegram exited"
            world.events.shouldBeEmpty()
            world.control.paths.shouldBeEmpty()
        }

        "an unhandled bot call fails the test" {
            val world =
                World(FakeControl(unhandled = listOf(UnhandledCall("sendPhoto", 404, "method not handled", "{}"))))
                    .started()

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Failure>()
            result.cause.message shouldContain "sendPhoto"
        }

        "a failed unhandled check fails the test with its error" {
            val world = World(FakeControl(unhandledStatus = HttpStatusCode.InternalServerError)).started()

            val result = world.runTest()

            result.shouldBeInstanceOf<TestResult.Error>()
            result.cause.message shouldContain "/control/unhandled"
        }

        "a failed test that captures logs prints both pods' logs since it started" {
            val world = World().started()

            val result = world.runTest(captureLogs = true, TestResult.Failure(1.milliseconds, AssertionError("boom")))

            result.shouldBeInstanceOf<TestResult.Failure>()
            world.runner
                .commandLines()
                .filter { "logs" in it }
                .forEach { it shouldContain "--since-time=$testStart" }
            world.logged.joinToString("\n") shouldContain "logs of deployment/split-telegram-bot"
            world.logged.joinToString("\n") shouldContain "logs of deployment/fake-telegram"
        }

        "an unhandled call in a test that captures logs also prints them" {
            val world =
                World(FakeControl(unhandled = listOf(UnhandledCall("sendPhoto", 404, "method not handled", "{}"))))
                    .started()

            world.runTest(captureLogs = true)

            world.logged.joinToString("\n") shouldContain "logs of deployment/split-telegram-bot"
        }

        "a passing test, or a failing one without capture, prints no logs" {
            val world = World().started()

            world.runTest(captureLogs = true)
            world.runTest(captureLogs = false, TestResult.Failure(1.milliseconds, AssertionError("boom")))

            world.logged.shouldBeEmpty()
        }
    })
