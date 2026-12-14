package split.e2e.smoke

import java.io.File
import java.time.Instant
import kotlin.time.TimeSource

const val CLUSTER_NAME = "split-e2e"
const val KUBE_CONTEXT = "kind-$CLUSTER_NAME"
const val PART_OF_LABEL = "app.kubernetes.io/part-of=$CLUSTER_NAME"
private const val LOG_LINES = 200
private val NO_WAIT = listOf("--wait=false", "--ignore-not-found")
private val FORWARDING = Regex("""^Forwarding from 127\.0\.0\.1:(\d+) -> """)

class PortForward(
    val process: RunningProcess,
    val localPort: Int,
)

// The Mac's default context is production, so every call pins the kind one.
@Suppress("TooManyFunctions")
class Kubectl(
    private val runner: CommandRunner,
    private val kubeconfig: File,
) {
    val isApiReady: Boolean get() {
        val requestTimeout = "--request-timeout=${Deadlines.KUBECTL_REQUEST.inWholeSeconds}s"
        return runner.run(command(listOf("get", "--raw", "/readyz", requestTimeout))).succeeded
    }

    fun apply(kustomizationDir: File): String = run(listOf("apply", "-k", kustomizationDir.path))

    fun rolloutStatus(
        namespace: String,
        deployment: String,
    ): String {
        val timeout = "--timeout=${Deadlines.ROLLOUT.inWholeSeconds}s"
        return run(listOf("-n", namespace, "rollout", "status", "deployment/$deployment", timeout))
    }

    fun rolloutRestart(
        namespace: String,
        deployment: String,
    ): String = run(listOf("-n", namespace, "rollout", "restart", "deployment/$deployment"))

    fun scale(
        namespace: String,
        deployment: String,
        replicas: Int,
    ): String = run(listOf("-n", namespace, "scale", "deployment/$deployment", "--replicas=$replicas"))

    fun portForward(
        namespace: String,
        service: String,
        remotePort: Int,
    ): PortForward {
        val process = runner.start(command(listOf("-n", namespace, "port-forward", "svc/$service", ":$remotePort")))
        val start = TimeSource.Monotonic.markNow()
        val seen = mutableListOf<String>()
        var localPort: Int? = null
        while (localPort == null) {
            val remaining = Deadlines.PORT_FORWARD - start.elapsedNow()
            val line = if (remaining.isPositive()) process.nextOutputLine(remaining) else null
            if (line == null) {
                process.stop()
                error(
                    "kubectl port-forward to svc/$service did not report a local port within " +
                        "${Deadlines.PORT_FORWARD}:\n${seen.joinToString("\n")}",
                )
            }
            seen += line
            localPort = FORWARDING.find(line)?.let { it.groupValues[1].toInt() }
        }
        return PortForward(process, localPort)
    }

    fun logs(
        namespace: String,
        deployment: String,
        since: Instant? = null,
    ): String {
        val window = since?.let { "--since-time=$it" } ?: "--tail=$LOG_LINES"
        val args = listOf("-n", namespace, "logs", "deployment/$deployment", "--all-containers", window)
        val result = runner.run(command(args))
        return result.stdout.ifBlank { result.stderr }
    }

    fun exec(
        namespace: String,
        deployment: String,
        container: String,
        command: List<String>,
    ): String = run(listOf("-n", namespace, "exec", "deployment/$deployment", "-c", container, "--") + command)

    fun deleteNamespace(namespace: String): String = run(listOf("delete", "namespace", namespace) + NO_WAIT)

    fun deleteLabelledNamespaces(): String = run(listOf("delete", "namespace", "-l", PART_OF_LABEL) + NO_WAIT)

    private fun command(args: List<String>): List<String> =
        listOf("kubectl", "--kubeconfig", kubeconfig.path, "--context", KUBE_CONTEXT) + args

    private fun run(args: List<String>): String = runner.runOrFail(command(args)).stdout
}
