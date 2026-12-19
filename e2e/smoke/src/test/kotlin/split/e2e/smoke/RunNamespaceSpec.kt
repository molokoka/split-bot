package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.engine.spec.tempdir
import io.kotest.matchers.collections.shouldContainInOrder
import io.kotest.matchers.collections.shouldHaveSize
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import java.io.File
import java.time.Instant
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

private const val KUBE = "kubectl --kubeconfig /kubeconfig --context kind-split-e2e"
private const val NS = "split-e2e-run1"

class RunNamespaceSpec :
    StringSpec({
        class World(
            val control: FakeControl = FakeControl(),
            portForwardAlive: Boolean = true,
            pollingDeadline: Duration = 300.milliseconds,
            portForwardOutput: (List<String>) -> List<String> = ::kubectlPortForwardOutput,
            log: ((String) -> Unit)? = null,
            failing: (String) -> Boolean = { false },
        ) {
            val root: File = tempdir()
            val controlPorts = mutableListOf<Int>()
            val runner =
                RecordingCommandRunner(startAlive = portForwardAlive, output = portForwardOutput) { command ->
                    val line = command.joinToString(" ")
                    when {
                        failing(line) -> failed("kubectl failed: $line")
                        "logs" in command -> ok("logs of ${command.first { it.startsWith("deployment/") }}")
                        else -> ok()
                    }
                }
            val logged = mutableListOf<String>()
            val namespace =
                RunNamespace(
                    kubectl = Kubectl(runner, File("/kubeconfig")),
                    repoRoot = root,
                    runId = "run1",
                    controlFor = {
                        controlPorts += it
                        control.client
                    },
                    log = log ?: { logged += it },
                    pollingDeadline = pollingDeadline,
                )

            fun lines() = runner.commandLines()
        }

        include(
            smokeEnvironmentContract {
                val world = World().apply { namespace.start() }
                ContractWorld(
                    world.namespace,
                    world.control,
                    world.runner,
                    world.logged,
                    dbExec = "$KUBE -n $NS exec deployment/split-telegram-bot -c sqlite --",
                )
            },
        )

        "a start applies the overlay, starts fake then bot, port-forwards and waits for polling" {
            val world = World()

            world.namespace.start()

            world.namespace.name shouldBe NS
            world.controlPorts shouldBe listOf(FORWARDED_PORT)
            world.lines() shouldBe
                listOf(
                    "$KUBE apply -k ${File(world.root, "e2e/smoke/build/namespaces/$NS").path}",
                    "$KUBE -n $NS rollout status deployment/fake-telegram --timeout=180s",
                    "$KUBE -n $NS scale deployment/split-telegram-bot --replicas=1",
                    "$KUBE -n $NS rollout status deployment/split-telegram-bot --timeout=180s",
                    "$KUBE -n $NS port-forward svc/fake-telegram :8081",
                )
            world.control.paths shouldContainInOrder listOf("GET /control/health")
        }

        "the generated kustomization puts the overlay in the run's labelled namespace" {
            val world = World()

            world.namespace.start()

            File(world.root, "e2e/smoke/build/namespaces/$NS/kustomization.yaml").readText() shouldBe
                """
                apiVersion: kustomize.config.k8s.io/v1beta1
                kind: Kustomization
                namespace: $NS
                resources:
                  - ../../../../k8s/overlays/e2e
                labels:
                  - pairs:
                      app.kubernetes.io/part-of: split-e2e

                """.trimIndent()
        }

        "a failed setup prints both pod logs before deleting the namespace" {
            val world = World(FakeControl(health = Health(botPolling = false)))

            shouldThrow<DeadlineExceeded> { world.namespace.start() }

            val lines = world.lines()
            val botLogs = lines.indexOfFirst { it.contains("logs deployment/split-telegram-bot") }
            val fakeLogs = lines.indexOfFirst { it.contains("logs deployment/fake-telegram") }
            val delete = lines.indexOf("$KUBE delete namespace $NS --wait=false --ignore-not-found")
            (botLogs in 0 until delete && fakeLogs in 0 until delete) shouldBe true
            world.logged.joinToString("\n") shouldContain "logs of deployment/split-telegram-bot"
            world.logged.joinToString("\n") shouldContain "logs of deployment/fake-telegram"
            world.runner.stopped shouldHaveSize 1
        }

        "a cleanup error after a failed start does not hide the start failure" {
            val world = World(FakeControl(health = Health(botPolling = false))) { it.contains("delete namespace") }

            val error = shouldThrow<DeadlineExceeded> { world.namespace.start() }

            error.suppressed.single().message shouldContain "delete namespace"
            world.runner.stopped shouldHaveSize 1
        }

        "a port-forward that exits during the start fails it at once, naming it" {
            val world =
                World(
                    FakeControl(health = Health(botPolling = false)),
                    portForwardAlive = false,
                    pollingDeadline = 30.seconds,
                )

            val error = shouldThrow<IllegalStateException> { world.namespace.start() }

            error.message shouldContain "kubectl port-forward to fake-telegram exited"
            world.lines().last() shouldBe "$KUBE delete namespace $NS --wait=false --ignore-not-found"
        }

        "a port-forward that never reports its local port fails the start, naming it" {
            val world = World(portForwardOutput = { emptyList() })

            val error = shouldThrow<IllegalStateException> { world.namespace.start() }

            error.message shouldContain "port-forward"
            world.lines().last() shouldBe "$KUBE delete namespace $NS --wait=false --ignore-not-found"
        }

        "delete stops the port-forward and deletes the namespace" {
            val world = World()
            world.namespace.start()

            world.namespace.delete()

            world.runner.stopped shouldHaveSize 1
            world.lines().last() shouldBe "$KUBE delete namespace $NS --wait=false --ignore-not-found"
        }

        "a port-forward that has exited since the start is reported, naming it" {
            val world = World()
            world.namespace.start()
            world.namespace.checkAlive()

            world.runner.processesAlive = false

            val error = shouldThrow<IllegalStateException> { world.namespace.checkAlive() }
            error.message shouldBe "kubectl port-forward to fake-telegram exited"
        }

        "restartBot restarts the bot, then waits until the new pod has polled" {
            val world = World()
            world.namespace.start()
            world.control.paths.clear()

            world.namespace.restartBot()

            world.lines() shouldContainInOrder
                listOf(
                    "$KUBE -n $NS rollout restart deployment/split-telegram-bot",
                    "$KUBE -n $NS rollout status deployment/split-telegram-bot --timeout=180s",
                )
            world.control.paths shouldContainInOrder listOf("POST /control/health/reset", "GET /control/health")
        }

        "logs since a time print both pods' logs from that time on" {
            val world = World()
            world.namespace.start()

            world.namespace.printLogs(since = Instant.parse("2026-12-13T10:15:30Z"))

            val since = "--all-containers --since-time=2026-12-13T10:15:30Z"
            world.lines().takeLast(2) shouldBe
                listOf(
                    "$KUBE -n $NS logs deployment/split-telegram-bot $since",
                    "$KUBE -n $NS logs deployment/fake-telegram $since",
                )
            world.logged.joinToString("\n") shouldContain "logs of deployment/fake-telegram"
        }

        "the run's chat and database are bound to its control client and namespace" {
            val world = World()
            world.namespace.start()

            world.namespace.telegramChat(-100).rendered() shouldBe ""
            world.namespace.botDatabase().reset()

            world.control.paths.last() shouldBe "GET /control/chats/-100"
            world.lines().last() shouldContain "-n $NS exec deployment/split-telegram-bot -c sqlite"
        }
    })
