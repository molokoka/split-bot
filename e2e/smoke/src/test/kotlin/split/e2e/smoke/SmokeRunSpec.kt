package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.types.shouldBeInstanceOf
import java.io.File

private fun target(name: String?): Pair<() -> SmokeTarget, RecordingCommandRunner> {
    val runner = RecordingCommandRunner()
    return { smokeTarget(name, File("/repo"), runner, runId = "run1") } to runner
}

class SmokeRunSpec :
    StringSpec({
        "a kind run uses the kind cluster" {
            val (target, runner) = target("kind")

            target().environment.shouldBeInstanceOf<RunNamespace>()
            runner.commands.shouldBeEmpty()
        }

        "a Compose run uses the Compose stack" {
            val (target, runner) = target("compose")

            target().shouldBeInstanceOf<ComposeRun>().environment.shouldBeInstanceOf<ComposeStack>()
            runner.commands.shouldBeEmpty()
        }

        "a run without a target fails naming both" {
            listOf(null, "", "k8s").forEach { name ->
                val (target, runner) = target(name)

                val error = shouldThrow<IllegalStateException> { target() }

                error.message shouldContain "split.e2e.target"
                error.message shouldContain "kind"
                error.message shouldContain "compose"
                runner.commands.shouldBeEmpty()
            }
        }
    })
