package split.e2e.smoke

import java.io.File
import java.time.Instant
import kotlin.time.Duration

const val FAKE_PORT = 8081

class RunNamespace(
    private val kubectl: Kubectl,
    private val repoRoot: File,
    runId: String,
    private val controlFor: (port: Int) -> ControlClient = { ControlClient("http://localhost:$it") },
    private val log: (String) -> Unit = ::println,
    private val pollingDeadline: Duration = Deadlines.BOT_POLLING,
) : SmokeEnvironment {
    val name = "$CLUSTER_NAME-$runId"
    private var portForward: RunningProcess? = null
    private var controlClient: ControlClient? = null

    override val control: ControlClient get() = controlClient ?: error("The run namespace $name has not started.")

    suspend fun start() {
        try {
            kubectl.apply(writeKustomization(repoRoot, name))
            kubectl.rolloutStatus(name, FAKE_SERVICE)
            kubectl.scale(name, BOT_SERVICE, 1)
            kubectl.rolloutStatus(name, BOT_SERVICE)
            val forward = kubectl.portForward(name, FAKE_SERVICE, FAKE_PORT)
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

    override suspend fun restartBot() {
        kubectl.rolloutRestart(name, BOT_SERVICE)
        kubectl.rolloutStatus(name, BOT_SERVICE)
        // The Recreate strategy has stopped the old pod by now, so whoever polls after the reset is the new one.
        control.resetHealth()
        waitForBotPolling()
    }

    override fun checkAlive() {
        check(portForward?.isAlive != false) { "kubectl port-forward to fake-telegram exited" }
    }

    override fun botDatabase(): BotDatabase = BotDatabase { kubectl.exec(name, BOT_SERVICE, DB_CONTAINER, it) }

    override fun printLogs(since: Instant?) {
        listOf(BOT_SERVICE, FAKE_SERVICE).forEach { deployment ->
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
            failFast = ::checkAlive,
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
        |  - ${File(repoRoot, "e2e/k8s/overlays/e2e").relativeTo(dir).path}
        |labels:
        |  - pairs:
        |      ${PART_OF_LABEL.replace("=", ": ")}
        |
        """.trimMargin(),
    )
    return dir
}
