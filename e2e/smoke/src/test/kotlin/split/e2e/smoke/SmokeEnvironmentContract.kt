package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.stringSpec
import io.kotest.matchers.collections.shouldContainInOrder
import io.kotest.matchers.collections.shouldNotBeEmpty
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.string.shouldStartWith
import java.time.Instant

private val since = Instant.parse("2026-12-13T10:15:30Z")

fun smokeEnvironmentContract(started: suspend () -> ContractWorld) =
    stringSpec {
        "the database runs sqlite3 in the sqlite container" {
            val world = started()
            world.runner.commands.clear()

            world.environment.botDatabase().reset()
            world.environment.botDatabase().query("SELECT 1")

            val (reset, query) = world.runner.commandLines()
            reset shouldStartWith "${world.dbExec} sh -c "
            reset shouldContain "sqlite3"
            query shouldStartWith "${world.dbExec} sqlite3 -readonly -json"
        }

        "a restart waits until the bot polls again" {
            val world = started()
            world.control.paths.clear()
            world.runner.commands.clear()

            world.environment.restartBot()

            world.runner.commands.shouldNotBeEmpty()
            world.control.paths shouldContainInOrder listOf("POST /control/health/reset", "GET /control/health")

            world.control.health = Health(botPolling = false)
            shouldThrow<DeadlineExceeded> { world.environment.restartBot() }
        }

        "logs cover the bot and the fake" {
            val world = started()
            world.runner.commands.clear()

            world.environment.printLogs(since)

            val logCommands = world.runner.commandLines().filter { " logs " in " $it " }
            logCommands.shouldNotBeEmpty()
            logCommands.forEach { it shouldContain since.toString() }
            val printed = world.logged.joinToString("\n")
            printed shouldContain BOT_SERVICE
            printed shouldContain FAKE_SERVICE
        }
    }
