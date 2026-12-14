package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldHaveSize
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.kotest.property.Arb
import io.kotest.property.arbitrary.stringPattern
import io.kotest.property.checkAll
import java.io.File

class KubectlSpec :
    StringSpec({
        "every kubectl command pins the kind context" {
            val name = Arb.stringPattern("[a-z][a-z0-9-]{0,20}")
            checkAll(name, name) { namespace, deployment ->
                val runner = RecordingCommandRunner()
                val kubectl = Kubectl(runner, File("/kubeconfig"))

                kubectl.apply(File("/tmp/$namespace"))
                kubectl.rolloutStatus(namespace, deployment)
                kubectl.rolloutRestart(namespace, deployment)
                kubectl.scale(namespace, deployment, 1)
                kubectl.portForward(namespace, deployment, 8081)
                kubectl.logs(namespace, deployment)
                kubectl.exec(namespace, deployment, "sidecar", listOf("true"))
                kubectl.deleteNamespace(namespace)
                kubectl.deleteLabelledNamespaces()

                runner.commands.size shouldBe 9
                runner.commands.forEach { command ->
                    command.first() shouldBe "kubectl"
                    command.windowed(2).any { it == listOf("--context", KUBE_CONTEXT) } shouldBe true
                }
            }
        }

        "the API readiness check gives up on a request that hangs" {
            val runner = RecordingCommandRunner()
            Kubectl(runner, File("/kubeconfig")).isApiReady

            runner.commandLines().single() shouldBe
                "kubectl --kubeconfig /kubeconfig --context kind-split-e2e get --raw /readyz --request-timeout=10s"
        }

        "rollout status waits up to the rollout deadline" {
            val runner = RecordingCommandRunner()
            Kubectl(runner, File("/kubeconfig")).rolloutStatus("ns", "fake-telegram")

            runner.commandLines().single() shouldBe
                "kubectl --kubeconfig /kubeconfig --context kind-split-e2e " +
                "-n ns rollout status deployment/fake-telegram --timeout=180s"
        }

        "port-forward lets kubectl pick a free local port and returns the one it reports" {
            val runner = RecordingCommandRunner()

            val forward = Kubectl(runner, File("/kubeconfig")).portForward("ns", "fake-telegram", 8081)

            forward.localPort shouldBe FORWARDED_PORT
            runner.commandLines().single() shouldBe
                "kubectl --kubeconfig /kubeconfig --context kind-split-e2e -n ns port-forward svc/fake-telegram :8081"
        }

        "a port-forward that exits without reporting a port is stopped and fails, naming it" {
            val runner = RecordingCommandRunner(output = { listOf("error: unable to forward port") })

            val error =
                shouldThrow<IllegalStateException> {
                    Kubectl(runner, File("/kubeconfig")).portForward("ns", "fake-telegram", 8081)
                }

            error.message shouldContain "port-forward"
            error.message shouldContain "error: unable to forward port"
            runner.stopped shouldHaveSize 1
        }
    })
