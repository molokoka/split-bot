package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.engine.spec.tempfile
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

        "a started process runs until stopped" {
            val process = ProcessCommandRunner().start(listOf("sh", "-c", "read line"))
            process.isAlive shouldBe true

            process.stop()

            process.isAlive shouldBe false
        }

        "a started process's output is read line by line" {
            val process = ProcessCommandRunner().start(listOf("sh", "-c", "echo first; echo second; read line"))

            process.nextOutputLine(5.seconds) shouldBe "first"
            process.nextOutputLine(5.seconds) shouldBe "second"
            process.stop()
        }

        "a process whose output has ended gives no more lines" {
            val process = ProcessCommandRunner().start(listOf("sh", "-c", "echo only"))

            process.nextOutputLine(5.seconds) shouldBe "only"
            process.nextOutputLine(5.seconds) shouldBe null
        }

        "a started process never blocks on output nobody reads" {
            val done = tempfile()
            done.delete()
            val script = "yes filler | head -n 50000; touch ${done.path}; read line"
            val process = ProcessCommandRunner().start(listOf("sh", "-c", script))

            waitUntil(10.seconds, "the process to write all its output") { done.exists() }
            process.stop()
        }
    })
