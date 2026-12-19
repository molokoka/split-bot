package split.e2e.smoke

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

// Every sqlite name lives here, the one file SourceRulesSpec lets mention it.
const val DB_IMAGE = "split-sqlite-sidecar:e2e"
const val DB_DOCKERFILE = "e2e/sqlite-sidecar/Dockerfile"
const val DB_CONTAINER = "sqlite"
private const val DB_PATH = "/data/split.db"
private const val BUSY_TIMEOUT = ".timeout 5000"
private val IDENTIFIER = Regex("[A-Za-z_][A-Za-z0-9_]*")

private val RESET_SCRIPT =
    """
    set -e
    tables=${'$'}(sqlite3 -cmd '$BUSY_TIMEOUT' $DB_PATH "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name <> 'flyway_schema_history'")
    { echo 'BEGIN;'; for t in ${'$'}tables; do echo "DELETE FROM \"${'$'}t\";"; done; echo 'COMMIT;'; } | sqlite3 -bail -cmd '$BUSY_TIMEOUT' $DB_PATH
    """.trimIndent()

// The bot's SQLite, reached through a helper container on its volume: setup plumbing, never a substitute for the chat.
class BotDatabase(
    private val execInDbContainer: (command: List<String>) -> String,
) {
    fun reset() {
        execInDbContainer(listOf("sh", "-c", RESET_SCRIPT))
    }

    fun count(table: String): Long {
        require(IDENTIFIER.matches(table)) { "\"$table\" is not a table name" }
        return query("SELECT COUNT(*) AS n FROM \"$table\"")
            .single()
            .getValue("n")
            .jsonPrimitive.long
    }

    fun query(sql: String): List<JsonObject> {
        val output = execInDbContainer(listOf("sqlite3", "-readonly", "-json", "-cmd", BUSY_TIMEOUT, DB_PATH, sql))
        if (output.isBlank()) return emptyList()
        return controlJson.parseToJsonElement(output).jsonArray.map { it.jsonObject }
    }
}
