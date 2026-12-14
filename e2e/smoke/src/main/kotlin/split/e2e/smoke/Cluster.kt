package split.e2e.smoke

import java.io.File
import kotlin.time.Duration.Companion.seconds

const val BOT_IMAGE = "split-telegram-bot:e2e"
const val FAKE_IMAGE = "split-fake-telegram:e2e"

private val requiredTools = listOf("kind", "docker", "kubectl")

// It outlives runs only to save creation time; it holds no test state.
class Cluster(
    private val runner: CommandRunner,
    private val kubectl: Kubectl,
    private val repoRoot: File,
    private val kubeconfig: File,
    private val env: (String) -> String?,
    private val apiWait: Wait = Wait(Deadlines.CLUSTER_API, pollInterval = 1.seconds),
) {
    private var createdByThisRun = false

    suspend fun setUp() {
        ensure()
        try {
            // A reused cluster may have only just restarted along with Docker, so its API can lag behind.
            waitUntil(apiWait.deadline, "the kind cluster's API", apiWait.pollInterval) { kubectl.isApiReady }
            sweepLeftoverNamespaces()
            buildAndLoadImages()
        } catch (
            @Suppress("TooGenericExceptionCaught") e: Exception,
        ) {
            runCatching { deleteIfCreatedByThisRun() }.exceptionOrNull()?.let(e::addSuppressed)
            throw e
        }
    }

    fun ensure() {
        requiredTools.forEach { tool ->
            check(runner.run(listOf("which", tool)).succeeded) { "$tool not found, install it with brew install $tool" }
        }
        check(runner.run(listOf("docker", "info")).succeeded) {
            "Docker isn't running, start Docker Desktop or run `colima start`"
        }
        val clusters =
            runner
                .runOrFail(listOf("kind", "get", "clusters"))
                .stdout
                .lines()
                .map { it.trim() }
        if (CLUSTER_NAME in clusters) {
            runner.runOrFail(kind("export", "kubeconfig"))
        } else {
            println("Creating kind cluster $CLUSTER_NAME...")
            runner.runOrFail(kind("create", "cluster"))
            createdByThisRun = true
        }
    }

    fun sweepLeftoverNamespaces() {
        kubectl.deleteLabelledNamespaces()
    }

    fun buildAndLoadImages() {
        println("Building $BOT_IMAGE, $FAKE_IMAGE and $DB_SIDECAR_IMAGE...")
        dockerBuild(BOT_IMAGE, "Dockerfile")
        dockerBuild(FAKE_IMAGE, "e2e/fake-telegram/Dockerfile")
        dockerBuild(DB_SIDECAR_IMAGE, DB_SIDECAR_DOCKERFILE, context = File(DB_SIDECAR_DOCKERFILE).parent)
        val images = listOf(BOT_IMAGE, FAKE_IMAGE, DB_SIDECAR_IMAGE)
        runner.runOrFail(listOf("kind", "load", "docker-image") + images + listOf("--name", CLUSTER_NAME))
    }

    fun deleteIfCreatedByThisRun() {
        if (createdByThisRun && env("E2E_KEEP_CLUSTER") == null) {
            runner.runOrFail(kind("delete", "cluster"))
            createdByThisRun = false
        }
    }

    private fun dockerBuild(
        image: String,
        dockerfile: String,
        context: String = ".",
    ) = runner.runOrFail(listOf("docker", "build", "-t", image, "-f", dockerfile, context), repoRoot)

    private fun kind(vararg args: String): List<String> =
        listOf("kind") + args + listOf("--name", CLUSTER_NAME, "--kubeconfig", kubeconfig.path)
}
