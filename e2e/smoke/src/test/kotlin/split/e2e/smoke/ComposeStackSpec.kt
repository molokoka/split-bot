package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.assertions.withClue
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.collections.shouldContain
import io.kotest.matchers.collections.shouldNotContain
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import java.io.File
import kotlin.time.Duration.Companion.milliseconds

private const val COMPOSE = "docker compose -p split-e2e-compose -f /repo/e2e/compose/compose.yaml"
private const val DOWN = "$COMPOSE down -v"
private const val UP = "$COMPOSE up -d --build"
private const val PORT = "$COMPOSE port fake-telegram 8081"
private const val LOGS = "$COMPOSE logs --no-color split-telegram-bot fake-telegram"
private const val FAKE_HOST_PORT = 49321

private class ComposeWorld(
    val control: FakeControl = FakeControl(),
    dockerRunning: Boolean = true,
    upFails: Boolean = false,
) {
    val controlPorts = mutableListOf<Int>()
    val logged = mutableListOf<String>()
    val runner =
        RecordingCommandRunner { command ->
            when (command.joinToString(" ")) {
                "docker info" -> if (dockerRunning) ok() else failed("Cannot connect to the Docker daemon")
                UP -> if (upFails) failed("failed to solve: cargo build exited 101") else ok()
                PORT -> ok("127.0.0.1:$FAKE_HOST_PORT\n")
                LOGS -> ok("bot and fake logs")
                else -> ok()
            }
        }
    val stack =
        ComposeStack(
            runner,
            File("/repo"),
            controlFor = {
                controlPorts += it
                control.client
            },
            log = { logged += it },
            pollingDeadline = 200.milliseconds,
        )
    val run = ComposeRun(stack)

    fun lines() = runner.commandLines()
}

class ComposeStackSpec :
    StringSpec({
        include(
            smokeEnvironmentContract {
                val world = ComposeWorld().apply { stack.up() }
                ContractWorld(world.stack, world.control, world.runner, world.logged, "$COMPOSE exec -T sqlite")
            },
        )

        "a stopped Docker fails with the start hint and starts nothing" {
            val world = ComposeWorld(dockerRunning = false)

            val error = shouldThrow<IllegalStateException> { world.stack.up() }

            error.message shouldContain "start Docker Desktop or run `colima start`"
            world.lines() shouldBe listOf("docker info")
        }

        "a failed up reports its output and takes the stack down" {
            val world = ComposeWorld(upFails = true)

            val error = shouldThrow<CommandFailed> { world.stack.up() }

            error.message shouldContain "cargo build exited 101"
            world.lines().last() shouldBe DOWN
            world.lines() shouldNotContain PORT
        }

        "a bot that never polls prints both services' logs and the stack is taken down" {
            val world = ComposeWorld(FakeControl(health = Health(botPolling = false)))

            shouldThrow<DeadlineExceeded> { world.stack.up() }

            world.lines().takeLast(2) shouldBe listOf(LOGS, DOWN)
            world.logged.joinToString("\n") shouldContain "bot and fake logs"
        }

        "up runs down, up, port, in that order, and the specs run between up and the final down" {
            val world = ComposeWorld()
            var seenBySpecs: List<String> = emptyList()

            world.run.around { seenBySpecs = world.lines() }

            seenBySpecs shouldBe listOf("docker info", DOWN, UP, PORT)
            world.lines() shouldBe seenBySpecs + DOWN
            world.control.paths shouldBe listOf("GET /control/health")
        }

        "the Compose run uses its own project and an ephemeral fake port" {
            val world = ComposeWorld()

            world.run.around { world.stack.telegramChat(-1) }

            world.lines().filter { it.startsWith("docker compose") && !it.startsWith(COMPOSE) }.shouldBeEmpty()
            world.controlPorts shouldBe listOf(FAKE_HOST_PORT)
        }

        "the stack is taken down with its volume however the run ends" {
            val failurePoints: Map<String, () -> ComposeWorld> =
                mapOf(
                    "up" to { ComposeWorld(upFails = true) },
                    "polling" to { ComposeWorld(FakeControl(health = Health(botPolling = false))) },
                    "specs" to { ComposeWorld() },
                )
            failurePoints.forEach { (point, world) ->
                withClue("a run failing at $point") {
                    val failing = world()

                    shouldThrow<Exception> { failing.run.around { error("the specs failed") } }

                    failing.lines().first { it != "docker info" } shouldBe DOWN
                    failing.lines().last() shouldBe DOWN
                    failing.lines() shouldContain UP
                }
            }
        }
    })
