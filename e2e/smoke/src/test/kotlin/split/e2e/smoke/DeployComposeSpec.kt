package split.e2e.smoke

import io.kotest.assertions.withClue
import io.kotest.core.spec.style.StringSpec
import io.kotest.engine.spec.tempdir
import io.kotest.matchers.collections.shouldContain
import io.kotest.matchers.collections.shouldHaveSize
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldMatch
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File

private val repoRoot = File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
private const val BOT_IMAGE = "rg.fr-par.scw.cloud/split/split-telegram-bot"
private const val DATA_FOLDER = "/mnt/split-data/bot"

private fun deployServices(workDir: File): Map<String, JsonObject> {
    File(repoRoot, "deploy/compose.yaml").copyTo(File(workDir, "compose.yaml"))
    File(workDir, ".env").writeText("TELEGRAM_BOT_TOKEN=dummy\n")
    File(workDir, ".env.cockpit").writeText("COCKPIT_TOKEN=dummy\n")
    val result =
        ProcessCommandRunner().runOrFail(
            listOf("docker", "compose", "-f", File(workDir, "compose.yaml").path, "config", "--format", "json"),
        )
    return Json
        .parseToJsonElement(result.stdout)
        .jsonObject
        .getValue("services")
        .jsonObject
        .mapValues { it.value.jsonObject }
}

private fun JsonObject.text(key: String): String? = this[key]?.jsonPrimitive?.content

private fun JsonObject.dataMounts(): List<JsonObject> =
    this["volumes"]
        ?.jsonArray
        .orEmpty()
        .map(JsonElement::jsonObject)
        .filter { it.text("target") == "/data" }

class DeployComposeSpec :
    StringSpec({
        "one bot service" {
            val services = deployServices(tempdir())

            val bots = services.filterValues { it.text("image").orEmpty().startsWith("$BOT_IMAGE:") }
            bots.keys shouldHaveSize 1
            val bot = bots.values.single()
            bot["deploy"]?.jsonObject?.get("replicas") shouldBe null
            bot["scale"] shouldBe null
            bot.text("restart") shouldBe "unless-stopped"
            val environment = bot.getValue("environment").jsonObject
            environment.text("TELEGRAM_BOT_TOKEN") shouldBe "dummy"
            environment.text("SPLIT_DB_PATH") shouldBe "/data/split.db"
            environment.text("TELEGRAM_BOT_USERNAME") shouldBe "EvenSplitBot"
        }

        "every image pinned" {
            val services = deployServices(tempdir())

            services.forEach { (name, service) ->
                withClue(name) {
                    service.text("image")!! shouldMatch Regex(""".+(:[0-9a-f]{7,40}|@sha256:[0-9a-f]{64})""")
                    service["build"] shouldBe null
                    service.text("restart") shouldBe "unless-stopped"
                }
            }
        }

        "data bound without creating the host path" {
            val services = deployServices(tempdir())

            val withData = services.filterValues { it.dataMounts().isNotEmpty() }
            withData.keys shouldBe setOf("split-telegram-bot", "backup")
            withData.forEach { (name, service) ->
                withClue(name) {
                    val mount = service.dataMounts().single()
                    mount.text("type") shouldBe "bind"
                    mount.text("source") shouldBe DATA_FOLDER
                    mount["bind"]!!.jsonObject.text("create_host_path") shouldBe "false"
                }
            }
        }

        "limits and log rotation set" {
            val services = deployServices(tempdir())

            val bot = services.values.single { it.text("image").orEmpty().startsWith("$BOT_IMAGE:") }
            bot.text("mem_limit") shouldBe (32 * 1024 * 1024).toString()
            bot.text("cpus") shouldBe "0.25"
            services.forEach { (name, service) ->
                withClue(name) {
                    val logging = service["logging"]!!.jsonObject
                    logging.text("driver") shouldBe "json-file"
                    val options = logging.getValue("options").jsonObject
                    options.keys shouldContain "max-size"
                    options.keys shouldContain "max-file"
                }
            }
        }

        "alloy reads the host read-only and gets its token from an ignored env file" {
            val alloy = deployServices(tempdir()).getValue("alloy")

            alloy["volumes"]!!
                .jsonArray
                .map(JsonElement::jsonObject)
                .filter { it.text("type") == "bind" }
                .forEach { mount -> withClue(mount.text("source")) { mount.text("read_only") shouldBe "true" } }
            alloy.getValue("environment").jsonObject.text("COCKPIT_TOKEN") shouldBe "dummy"
            val ignored =
                ProcessCommandRunner().run(listOf("git", "check-ignore", "deploy/.env.cockpit"), workingDir = repoRoot)
            ignored.exitCode shouldBe 0
        }

        "the deploy env file is never committed" {
            val result =
                ProcessCommandRunner().run(listOf("git", "check-ignore", "deploy/.env"), workingDir = repoRoot)

            result.exitCode shouldBe 0
            result.stdout.trim() shouldBe "deploy/.env"
        }
    })
