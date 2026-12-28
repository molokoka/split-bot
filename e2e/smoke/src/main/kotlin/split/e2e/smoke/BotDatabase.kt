package split.e2e.smoke

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

// Every sqlite name lives here, the one file SourceRulesSpec lets mention it.
const val DB_CONTAINER = "sqlite"
private const val DB_PATH = "/data/split.db"
private const val BUSY_TIMEOUT = ".timeout 5000"
private val IDENTIFIER = Regex("[A-Za-z_][A-Za-z0-9_]*")

private const val SEEN_DAY = "2026-12-28"

private val RESET_SCRIPT =
    """
    set -e
    tables=${'$'}(sqlite3 -cmd '$BUSY_TIMEOUT' $DB_PATH "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name <> 'flyway_schema_history'")
    { echo 'BEGIN;'; for t in ${'$'}tables; do echo "DELETE FROM \"${'$'}t\";"; done; echo 'COMMIT;'; } | sqlite3 -bail -cmd '$BUSY_TIMEOUT' $DB_PATH
    """.trimIndent()

data class VocabularyCandidate(
    val slug: String,
    val term: String,
    val definition: String,
    val example: String,
    val usage: Int,
)

private fun quoted(text: String): String = "'${text.replace("'", "''")}'"

private fun insertOf(candidate: VocabularyCandidate): String {
    val slug = quoted(candidate.slug)
    val texts = listOf(candidate.term, candidate.definition, candidate.example).joinToString(", ", transform = ::quoted)
    return """
        INSERT INTO concept (slug, term, definition, example, difficulty, status, created_day)
        VALUES ($slug, $texts, 1, 'candidate', '$SEEN_DAY');
        INSERT INTO sighting (concept, session_id, project, day, kind, count)
        VALUES ($slug, 'smoke', '/smoke', '$SEEN_DAY', 'asked', ${candidate.usage});
        """.trimIndent()
}

private fun insertOfDueCard(
    term: String,
    definition: String,
): String {
    val slug = quoted(term.replace(' ', '-'))
    val front = quoted("What is “$term”?")
    val back = quoted(definition)
    return """
        INSERT INTO concept (slug, term, definition, example, difficulty, status, created_day)
        VALUES ($slug, ${quoted(term)}, $back, '', 1, 'kept', date('now'));
        INSERT INTO card (concept, kind, front, back, step, due_day, created_day)
        VALUES ($slug, 'recognition', $front, $back, 0, date('now'), date('now'));
        """.trimIndent()
}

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

    fun addCandidates(vararg candidates: VocabularyCandidate) {
        val inserts = candidates.joinToString("\n") { insertOf(it) }
        execInTransaction(inserts)
    }

    fun givenDueCard(
        term: String,
        definition: String,
    ) {
        execInTransaction(insertOfDueCard(term, definition))
    }

    fun query(sql: String): List<JsonObject> {
        val output = execInDbContainer(listOf("sqlite3", "-readonly", "-json", "-cmd", BUSY_TIMEOUT, DB_PATH, sql))
        if (output.isBlank()) return emptyList()
        return controlJson.parseToJsonElement(output).jsonArray.map { it.jsonObject }
    }

    private fun execInTransaction(statements: String) {
        execInDbContainer(listOf("sqlite3", "-bail", "-cmd", BUSY_TIMEOUT, DB_PATH, "BEGIN;\n$statements\nCOMMIT;"))
    }
}
