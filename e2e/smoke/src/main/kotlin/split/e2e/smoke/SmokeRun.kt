package split.e2e.smoke

import java.io.File

// The one run's wiring, built on first use so unit tests never touch it.
object SmokeRun {
    private val repoRoot by lazy {
        File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
    }
    private val kubeconfig by lazy { File(repoRoot, "e2e/smoke/build/kind-$CLUSTER_NAME.kubeconfig") }
    private val runner = ProcessCommandRunner()
    private val kubectl by lazy { Kubectl(runner, kubeconfig) }

    val cluster by lazy { Cluster(runner, kubectl, repoRoot, kubeconfig, System::getenv) }
    val namespace by lazy {
        RunNamespace(kubectl, repoRoot, runId = System.currentTimeMillis().toString(Character.MAX_RADIX))
    }
}
