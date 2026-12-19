package split.e2e.smoke

import java.io.File

const val TARGET_PROPERTY = "split.e2e.target"

fun smokeTarget(
    name: String?,
    repoRoot: File,
    runner: CommandRunner,
    runId: String,
): SmokeTarget =
    when (name) {
        "kind" -> {
            val kubeconfig = File(repoRoot, "e2e/smoke/build/kind-$CLUSTER_NAME.kubeconfig")
            val kubectl = Kubectl(runner, kubeconfig)
            KindRun(
                Cluster(runner, kubectl, repoRoot, kubeconfig, System::getenv),
                RunNamespace(kubectl, repoRoot, runId),
            )
        }
        "compose" -> ComposeRun(ComposeStack(runner, repoRoot))
        else -> error("Set $TARGET_PROPERTY to kind or compose (got ${name?.let { "\"$it\"" } ?: "nothing"})")
    }

// The one run's wiring, built on first use so unit tests never touch it.
object SmokeRun {
    private val repoRoot by lazy {
        File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
    }

    val target: SmokeTarget by lazy {
        smokeTarget(
            System.getProperty(TARGET_PROPERTY),
            repoRoot,
            ProcessCommandRunner(),
            runId = System.currentTimeMillis().toString(Character.MAX_RADIX),
        )
    }

    val environment: SmokeEnvironment get() = target.environment
}
