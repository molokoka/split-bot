package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldContain
import io.kotest.matchers.collections.shouldNotContain
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import java.io.File
import kotlin.time.Duration.Companion.milliseconds

private val repoRoot = File("/repo")
private val kubeconfig = File("/repo/e2e/smoke/build/kubeconfig")

private class ClusterWorld(
    tools: Set<String> = setOf("kind", "docker", "kubectl"),
    dockerRunning: Boolean = true,
    clusterExists: Boolean = false,
    keepCluster: Boolean = false,
    buildFails: Boolean = false,
    apiFailures: Int = 0,
) {
    private var apiChecks = 0
    val runner =
        RecordingCommandRunner { command ->
            when {
                command.first() == "which" -> if (command[1] in tools) ok("/usr/bin/${command[1]}") else failed("")
                command == listOf("docker", "info") -> if (dockerRunning) ok() else failed("Cannot connect")
                command == listOf("kind", "get", "clusters") -> ok(if (clusterExists) "other\nsplit-e2e\n" else "")
                buildFails && command.take(2) == listOf("docker", "build") -> failed("build failed")
                command.windowed(3).contains(listOf("get", "--raw", "/readyz")) ->
                    if (apiChecks++ < apiFailures) failed("connection refused") else ok("ok")
                else -> ok()
            }
        }
    val cluster =
        Cluster(
            runner,
            Kubectl(runner, kubeconfig),
            repoRoot,
            kubeconfig,
            env = { name -> if (name == "E2E_KEEP_CLUSTER" && keepCluster) "1" else null },
            apiWait = Wait(deadline = 200.milliseconds, pollInterval = 1.milliseconds),
        )

    fun ran(prefix: String): Boolean = runner.commandLines().any { it.startsWith(prefix) }
}

class ClusterSpec :
    StringSpec({
        "a missing tool fails with its install hint" {
            val world = ClusterWorld(tools = setOf("docker", "kubectl"))

            val error = shouldThrow<IllegalStateException> { world.cluster.setUp() }

            error.message shouldContain "kind not found, install it with brew install kind"
            world.runner.commands.all { it.first() == "which" } shouldBe true
        }

        "a stopped Docker daemon fails with a hint to start Docker Desktop or Colima" {
            val world = ClusterWorld(dockerRunning = false)

            val error = shouldThrow<IllegalStateException> { world.cluster.setUp() }

            error.message shouldContain "Docker isn't running, start Docker Desktop or run `colima start`"
            world.ran("kind") shouldBe false
        }

        "an existing cluster is reused and never deleted" {
            val world = ClusterWorld(clusterExists = true)

            world.cluster.setUp()
            world.cluster.deleteIfCreatedByThisRun()

            world.ran("kind create cluster") shouldBe false
            world.ran("kind delete cluster") shouldBe false
            world.runner.commandLines() shouldContain
                "kind export kubeconfig --name split-e2e --kubeconfig ${kubeconfig.path}"
        }

        "a missing cluster is created and deleted at the end" {
            val world = ClusterWorld()

            world.cluster.setUp()
            world.cluster.deleteIfCreatedByThisRun()

            val lines = world.runner.commandLines()
            lines shouldContain "kind create cluster --name split-e2e --kubeconfig ${kubeconfig.path}"
            lines shouldContain "kind delete cluster --name split-e2e --kubeconfig ${kubeconfig.path}"
        }

        "a created cluster is deleted only once, however often the end is reached" {
            val world = ClusterWorld()

            world.cluster.setUp()
            world.cluster.deleteIfCreatedByThisRun()
            world.cluster.deleteIfCreatedByThisRun()

            world.runner.commandLines().count { it.startsWith("kind delete cluster") } shouldBe 1
        }

        "a cluster created with E2E_KEEP_CLUSTER set is kept at the end" {
            val world = ClusterWorld(keepCluster = true)

            world.cluster.setUp()
            world.cluster.deleteIfCreatedByThisRun()

            world.ran("kind create cluster") shouldBe true
            world.ran("kind delete cluster") shouldBe false
        }

        "leftover labelled namespaces are deleted before images are loaded" {
            val world = ClusterWorld(clusterExists = true)

            world.cluster.setUp()

            val lines = world.runner.commandLines()
            val sweep = lines.indexOfFirst { it.contains("delete namespace -l $PART_OF_LABEL") }
            val botBuild = lines.indexOf("docker build -t split-telegram-bot:e2e -f Dockerfile .")
            val fakeBuild = lines.indexOf("docker build -t split-fake-telegram:e2e -f e2e/fake-telegram/Dockerfile .")
            val load = lines.indexOf("kind load docker-image $BOT_IMAGE $FAKE_IMAGE $DB_SIDECAR_IMAGE --name split-e2e")
            (sweep >= 0 && botBuild > sweep && fakeBuild > sweep && load > botBuild && load > fakeBuild) shouldBe true
            lines shouldNotContain "kind create cluster --name split-e2e --kubeconfig ${kubeconfig.path}"
        }

        "the sidecar image is built and loaded with the others" {
            val world = ClusterWorld(clusterExists = true)

            world.cluster.setUp()

            val lines = world.runner.commandLines()
            val sidecarArgs = "-t $DB_SIDECAR_IMAGE -f $DB_SIDECAR_DOCKERFILE ${File(DB_SIDECAR_DOCKERFILE).parent}"
            val sidecarBuild = lines.indexOf("docker build $sidecarArgs")
            val load = lines.indexOf("kind load docker-image $BOT_IMAGE $FAKE_IMAGE $DB_SIDECAR_IMAGE --name split-e2e")
            (sidecarBuild >= 0 && load > sidecarBuild) shouldBe true
        }

        "a reused cluster's API is waited for before anything else talks to it" {
            val world = ClusterWorld(clusterExists = true, apiFailures = 3)

            world.cluster.setUp()

            val lines = world.runner.commandLines()
            val readyChecks = lines.withIndex().filter { it.value.contains("get --raw /readyz") }
            val sweep = lines.indexOfFirst { it.contains("delete namespace -l $PART_OF_LABEL") }
            readyChecks.size shouldBe 4
            (readyChecks.last().index < sweep) shouldBe true
        }

        "a cluster API that never answers fails setup with a timeout" {
            val world = ClusterWorld(clusterExists = true, apiFailures = Int.MAX_VALUE)

            val error = shouldThrow<DeadlineExceeded> { world.cluster.setUp() }

            error.message shouldContain "the kind cluster's API"
            world.ran("docker build") shouldBe false
        }

        "a failed image build deletes the cluster this run created" {
            val world = ClusterWorld(buildFails = true)

            shouldThrow<IllegalStateException> { world.cluster.setUp() }

            world.ran("kind delete cluster") shouldBe true
        }

        "a failed image build keeps a cluster the run reused" {
            val world = ClusterWorld(clusterExists = true, buildFails = true)

            shouldThrow<IllegalStateException> { world.cluster.setUp() }

            world.ran("kind delete cluster") shouldBe false
        }
    })
