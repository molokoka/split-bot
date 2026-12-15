package split.e2e.smoke

import java.io.File
import java.time.Instant
import kotlin.time.Duration

const val BOT_DEPLOYMENT = "split-telegram-bot"
const val FAKE_DEPLOYMENT = "fake-telegram"
const val FAKE_PORT = 8081

class RunNamespace(
    private val kubectl: Kubectl,
    private val repoRoot: File,
    runId: String,
    private val controlFor: (port: Int) -> ControlClient = { ControlClient("http://localhost:$it") },
    private val log: (String) -> Unit = ::println,
    private val pollingDeadline: Duration = Deadlines.BOT_POLLING,
) {
    val name = "$CLUSTER_NAME-$runId"
    private var portForward: RunningProcess? = null
    private var controlClient: ControlClient? = null

    val control: ControlClient get() = controlClient ?: error("The run namespace $name has not started.")

    suspend fun start() {
        try {
            kubectl.apply(writeKustomization(repoRoot, name))
            kubectl.rolloutStatus(name, FAKE_DEPLOYMENT)
            kubectl.scale(name, BOT_DEPLOYMENT, 1)
            kubectl.rolloutStatus(name, BOT_DEPLOYMENT)
            val forward = kubectl.portForward(name, FAKE_DEPLOYMENT, FAKE_PORT)
            portForward = forward.process
            controlClient = controlFor(forward.localPort)
            waitForBotPolling()
        } catch (
            @Suppress("TooGenericExceptionCaught") e: Exception,
        ) {
            listOf({ printLogs() }, { delete() }).forEach { cleanup ->
                runCatching(cleanup).exceptionOrNull()?.let(e::addSuppressed)
            }
            throw e
        }
    }

    suspend fun restartBot() {
        kubectl.rolloutRestart(name, BOT_DEPLOYMENT)
        kubectl.rolloutStatus(name, BOT_DEPLOYMENT)
        // The Recreate strategy has stopped the old pod by now, so whoever polls after the reset is the new one.
        control.resetHealth()
        waitForBotPolling()
    }

    fun checkPortForwardAlive() {
        check(portForward?.isAlive != false) { "kubectl port-forward to fake-telegram exited" }
    }

    fun telegramChat(chatId: Long): TelegramChat = TelegramChat(control, chatId)

    fun telegramDm(persona: Persona): TelegramChat = TelegramChat.dm(control, persona)

    fun botDatabase(): BotDatabase = BotDatabase(kubectl, name)

    fun printLogs(since: Instant? = null) {
        listOf(BOT_DEPLOYMENT, FAKE_DEPLOYMENT).forEach { deployment ->
            log("----- logs of $deployment in $name -----\n${kubectl.logs(name, deployment, since)}")
        }
    }

    fun delete() {
        try {
            portForward?.stop()
            controlClient?.close()
        } finally {
            kubectl.deleteNamespace(name)
        }
    }

    private suspend fun waitForBotPolling() {
        waitUntil(
            pollingDeadline,
            "the bot to poll fake-telegram",
            failFast = ::checkPortForwardAlive,
        ) { control.health().botPolling }
    }
}

private fun writeKustomization(
    repoRoot: File,
    namespace: String,
): File {
    val dir = File(repoRoot, "e2e/smoke/build/namespaces/$namespace").apply { mkdirs() }
    File(dir, "kustomization.yaml").writeText(
        """
        |apiVersion: kustomize.config.k8s.io/v1beta1
        |kind: Kustomization
        |namespace: $namespace
        |resources:
        |  - ${File(repoRoot, "k8s/overlays/e2e").relativeTo(dir).path}
        |labels:
        |  - pairs:
        |      ${PART_OF_LABEL.replace("=", ": ")}
        |
        """.trimMargin(),
    )
    return dir
}
