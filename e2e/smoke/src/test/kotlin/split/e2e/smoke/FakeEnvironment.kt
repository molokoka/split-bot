package split.e2e.smoke

import java.time.Instant
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds

const val FAKE_DB_EXEC = "exec sqlite"

class FakeEnvironment(
    val fake: FakeControl = FakeControl(),
    private val log: (String) -> Unit = {},
    private val pollingDeadline: Duration = 300.milliseconds,
) : SmokeEnvironment {
    val runner =
        RecordingCommandRunner { command -> ok(if (command.first() == "logs") "logs of ${command.last()}" else "") }
    var alive = true

    override val control: ControlClient = fake.client

    override fun botDatabase(): BotDatabase = BotDatabase { runner.runOrFail(FAKE_DB_EXEC.split(" ") + it).stdout }

    override suspend fun restartBot() {
        runner.runOrFail(listOf("restart", BOT_SERVICE))
        control.resetHealth()
        waitUntil(pollingDeadline, "the bot to poll fake-telegram") { control.health().botPolling }
    }

    override fun printLogs(since: Instant?) {
        listOf(BOT_SERVICE, FAKE_SERVICE).forEach { service ->
            log(runner.runOrFail(listOf("logs", "--since", since.toString(), service)).stdout)
        }
    }

    override fun checkAlive() {
        check(alive) { "the fake environment is down" }
    }
}
