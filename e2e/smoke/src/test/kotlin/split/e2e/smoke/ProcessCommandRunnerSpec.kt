package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import kotlin.time.Duration.Companion.seconds

class ProcessCommandRunnerSpec :
    StringSpec({
        "a command's exit code, stdout and stderr are captured" {
            ProcessCommandRunner().run(listOf("sh", "-c", "echo out; echo err >&2; exit 3")) shouldBe
                CommandResult(3, "out\n", "err\n")
        }

        "a command that runs past its timeout is killed and fails, saying so" {
            val runner = ProcessCommandRunner(timeout = 1.seconds)

            val result = runner.run(listOf("sh", "-c", "echo started; exec sleep 30"))

            result.succeeded shouldBe false
            result.stderr shouldContain "timed out after 1s"
        }
    })
