package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.string.shouldNotContain
import io.kotest.matchers.string.shouldStartWith
import kotlinx.serialization.json.JsonPrimitive
import java.io.File

private const val EXEC =
    "kubectl --kubeconfig /kubeconfig --context kind-split-e2e " +
        "-n ns exec deployment/split-telegram-bot -c sqlite --"

private fun database(respond: (List<String>) -> CommandResult = { ok() }): Pair<BotDatabase, RecordingCommandRunner> {
    val runner = RecordingCommandRunner(respond = respond)
    val kubectl = Kubectl(runner, File("/kubeconfig"))
    return BotDatabase { kubectl.exec("ns", BOT_SERVICE, DB_CONTAINER, it) } to runner
}

class BotDatabaseSpec :
    StringSpec({
        "reset deletes from every table but flyway's in one exec" {
            val (db, runner) = database()

            db.reset()

            val command = runner.commandLines().single()
            command shouldStartWith "$EXEC sh -c "
            command shouldContain "SELECT name FROM sqlite_master WHERE type='table'"
            command shouldContain "name NOT LIKE 'sqlite_%'"
            command shouldContain "name <> 'flyway_schema_history'"
            command shouldContain "echo 'BEGIN;'"
            command shouldContain "DELETE FROM"
            command shouldContain "echo 'COMMIT;'"
            command shouldNotContain "expense"
        }

        "count reads one row count as JSON" {
            val (db, runner) = database { ok("[{\"n\":20}]\n") }

            db.count("expense") shouldBe 20L

            runner.commands.single() shouldBe
                EXEC.split(" ") +
                listOf("sqlite3", "-readonly", "-json", "-cmd", ".timeout 5000", "/data/split.db") +
                "SELECT COUNT(*) AS n FROM \"expense\""
        }

        "count refuses a table name that is not a plain identifier" {
            val (db, runner) = database()

            shouldThrow<IllegalArgumentException> { db.count("expense; DROP TABLE member") }

            runner.commands.shouldBeEmpty()
        }

        "query returns each row as JSON, and no rows when sqlite prints nothing" {
            val (db, _) = database { command -> if ("SELECT 1 AS a" in command) ok("[{\"a\":1}]") else ok("") }

            db.query("SELECT 1 AS a") shouldBe listOf(mapOf("a" to JsonPrimitive(1)))
            db.query("SELECT a FROM empty").shouldBeEmpty()
        }

        "a failed exec fails naming the command" {
            val (db, _) = database { failed("container not found") }

            val error = shouldThrow<CommandFailed> { db.reset() }

            error.message shouldContain "-c sqlite"
            error.message shouldContain "container not found"
        }
    })
