package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.collections.shouldNotBeEmpty
import java.io.File

private val repoRoot = File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
private val e2eModules = listOf("e2e/smoke", "e2e/fake-telegram").map { File(repoRoot, it) }

private fun kotlinSources(module: File): List<File> =
    File(module, "src").walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()

private fun suiteSources(module: File): List<File> =
    listOf("main", "smoke").flatMap { set ->
        File(module, "src/$set").walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()
    }

private fun List<File>.matching(pattern: Regex): List<String> =
    flatMap { file ->
        file.readLines().mapIndexedNotNull { index, line ->
            "${file.relativeTo(repoRoot)}:${index + 1}: $line".takeIf { pattern.containsMatchIn(line) }
        }
    }

class SourceRulesSpec :
    StringSpec({
        "e2e modules import no bot code" {
            val sources = e2eModules.flatMap(::kotlinSources)
            sources.shouldNotBeEmpty()

            sources.matching(Regex("""^import split\.(core|storage|telegram)\b""")).shouldBeEmpty()
            val suite = e2eModules.flatMap(::suiteSources).filterNot { it.name == "BotDatabase.kt" }
            suite.matching(Regex("""(?i)sqlite|split\.db""")).shouldBeEmpty()
            e2eModules.map { File(it, "build.gradle.kts") }.matching(Regex("""project\(""")).shouldBeEmpty()
        }

        "smoke specs use the database only to count rows" {
            val specs = suiteSources(File(repoRoot, "e2e/smoke")).filter { "/src/smoke/" in it.path }
            specs.shouldNotBeEmpty()

            specs.matching(Regex("""\.(query|reset)\(""")).shouldBeEmpty()
        }

        "smoke code waits only on conditions" {
            val sources = kotlinSources(File(repoRoot, "e2e/smoke")).filterNot { it.name == "Deadlines.kt" }
            sources.shouldNotBeEmpty()

            sources.matching(Regex("""Thread\.""" + "sleep" + """|\bdelay\(""")).shouldBeEmpty()
        }
    })
