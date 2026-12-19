package split.e2e.smoke

import java.io.File
import java.time.Instant
import kotlin.time.Duration

const val COMPOSE_PROJECT = "split-e2e-compose"
const val COMPOSE_FILE = "e2e/compose/compose.yaml"

class ComposeStack(
    private val runner: CommandRunner,
    private val repoRoot: File,
    private val controlFor: (port: Int) -> ControlClient = { ControlClient("http://localhost:$it") },
    private val log: (String) -> Unit = ::println,
    private val pollingDeadline: Duration = Deadlines.BOT_POLLING,
) : SmokeEnvironment {
    private var controlClient: ControlClient? = null

    override val control: ControlClient get() = controlClient ?: error("The Compose stack $COMPOSE_PROJECT is not up.")

    suspend fun up() {
        runner.requireDockerRunning()
        down()
        try {
            compose(listOf("up", "-d", "--build"))
            controlClient = controlFor(fakeHostPort())
            waitForBotPolling()
        } catch (
            @Suppress("TooGenericExceptionCaught") e: Exception,
        ) {
            runCatching { down() }.exceptionOrNull()?.let(e::addSuppressed)
            throw e
        }
    }

    override fun botDatabase(): BotDatabase = BotDatabase { compose(listOf("exec", "-T", DB_CONTAINER) + it).stdout }

    override suspend fun restartBot() {
        // Restart stops the old container before starting the new one, so whoever polls after the reset is the new bot.
        compose(listOf("restart", BOT_SERVICE))
        control.resetHealth()
        waitForBotPolling()
    }

    override fun printLogs(since: Instant?) {
        val window = since?.let { listOf("--since", it.toString()) }.orEmpty()
        val logs = compose(listOf("logs", "--no-color") + window + listOf(BOT_SERVICE, FAKE_SERVICE)).stdout
        log("----- logs of $BOT_SERVICE and $FAKE_SERVICE in $COMPOSE_PROJECT -----\n$logs")
    }

    override fun checkAlive() = Unit

    fun down() {
        try {
            controlClient?.close()
            controlClient = null
        } finally {
            compose(listOf("down", "-v"))
        }
    }

    private fun fakeHostPort(): Int {
        val address = compose(listOf("port", FAKE_SERVICE, FAKE_PORT.toString())).stdout.trim()
        return address.substringAfterLast(':').toIntOrNull()
            ?: error("`docker compose port` gave no host port for $FAKE_SERVICE: \"$address\"")
    }

    private suspend fun waitForBotPolling() {
        try {
            waitUntil(pollingDeadline, "the bot to poll fake-telegram") { control.health().botPolling }
        } catch (e: DeadlineExceeded) {
            runCatching { printLogs() }.exceptionOrNull()?.let(e::addSuppressed)
            throw e
        }
    }

    private fun compose(args: List<String>): CommandResult =
        runner.runOrFail(
            listOf("docker", "compose", "-p", COMPOSE_PROJECT, "-f", File(repoRoot, COMPOSE_FILE).path) + args,
            repoRoot,
        )
}
